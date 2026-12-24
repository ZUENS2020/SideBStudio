//! Slint controller. No platform IDs, paths or service-specific actions here.
use super::*;
use serde_json::{Value, json};
use side_b::provider::{self, Session};
use side_b::source_queue::{Cursor, Pagination};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
#[path = "source_sidebar.rs"]
mod sidebar;
static GENERATION: AtomicU64 = AtomicU64::new(0);
#[derive(Default, Clone)]
struct Location {
    key: String,
    title: String,
    pages: Pagination,
    pick: Option<String>,
}
#[derive(Default)]
struct Browser {
    mount: String,
    location: Location,
    parents: Vec<Location>,
    rows: Vec<Value>,
    pending: Option<(String, String, Value)>,
}
thread_local! {static STATE:RefCell<Browser>=RefCell::default();}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}
fn next() -> u64 {
    GENERATION.fetch_add(1, Ordering::Relaxed) + 1
}
fn current(g: u64) -> bool {
    GENERATION.load(Ordering::Relaxed) == g
}
fn message(u: &Studio, msg: &str) {
    u.set_source_busy(false);
    u.set_source_note(msg.into());
}
fn reset(u: &Studio) {
    next();
    u.set_source_items(Default::default());
    u.set_source_question("".into());
    u.set_source_auth(false);
    u.set_source_connected(false);
    u.set_source_quality("".into());
    u.set_source_prev(false);
    u.set_source_more(false);
    u.set_source_code(Default::default());
    u.set_source_open(true);
    u.set_source_busy(false);
}
fn show(u: &Studio, b: &mut Browser, rows: Vec<Value>, more: bool) {
    let src = provider::session(&b.mount);
    let items = rows
        .iter()
        .map(|r| {
            let allowed = |op: &str| {
                src.as_ref().is_some_and(|s| s.allows(op))
                    && r["actions"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| x == op))
            };
            SourceItem {
                account: r["type"] == "account",
                key: text(&r["key"]).into(),
                album: text(&r["album"]).into(),
                title: text(&r["title"]).into(),
                detail: text(&r["detail"]).into(),
                track: r["type"] == "track",
                heart: allowed("favorite"),
                liked: src.as_ref().is_some_and(|s| s.liked(text(&r["key"]))),
                add: allowed("add"),
                remove: allowed("remove"),
                rename: allowed("rename") && b.location.pick.is_none(),
                delete: allowed("delete") && b.location.pick.is_none(),
                create: allowed("create"),
                unsubscribe: allowed("subscribe"),
            }
        })
        .collect::<Vec<_>>();
    b.rows = rows;
    u.set_source_items(ModelRc::new(VecModel::from(items)));
    u.set_source_title(b.location.title.as_str().into());
    u.set_source_connected(src.is_some());
    u.set_source_offset(b.location.pages.current.offset as i32);
    u.set_source_prev(b.location.pages.current.offset > 0);
    u.set_source_more(more);
    message(
        u,
        if b.rows.is_empty() {
            "暂无内容"
        } else if b.location.pick.is_some() {
            "选择要加入的歌单"
        } else if let Some(s) = src.as_ref() {
            &s.name
        } else {
            " "
        },
    );
}
fn home(u: &Studio, b: &mut Browser, filter: &str) {
    reset(u);
    *b = Browser::default();
    b.location.title = "音乐来源".into();
    let mut rows = Vec::new();
    for p in plugins::current().iter().filter(|p| {
        p.active()
            && p.info.kind == plugins::Kind::Provider
            && (filter.is_empty() || filter == p.info.id)
    }) {
        for (mount, name) in provider::accounts()
            .into_iter()
            .filter(|(k, _)| k.split_once('/').is_some_and(|(id, _)| id == p.info.id))
        {
            rows.push(json!({"type":"account","key":mount,"title":name,"detail":"查看来源"}));
        }
        let local = p
            .info
            .provider
            .as_ref()
            .and_then(|s| s.vfs.as_deref())
            .is_some_and(|v| v.backend == "directory");
        rows.push(json!({"type":"login","key":p.info.id,"title":p.info.name,"detail":if local{"挂载只读目录"}else{"连接账号"}}));
    }
    show(u, b, rows, false);
    message(u, "可在设置的插件页管理联网权限");
}
pub fn open(u: &Studio, id: &str) {
    STATE.with_borrow_mut(|b| home(u, b, id));
}
fn qr_image(qr: qrcode::QrCode) -> slint::Image {
    let n = qr.width() + 8;
    let mut pixels = SharedPixelBuffer::<slint::Rgb8Pixel>::new(n as u32, n as u32);
    pixels.make_mut_bytes().fill(255);
    for y in 0..qr.width() {
        for x in 0..qr.width() {
            if qr[(x, y)] == qrcode::Color::Dark {
                pixels.make_mut_slice()[(y + 4) * n + x + 4] = [0, 0, 0].into();
            }
        }
    }
    slint::Image::from_rgb8(pixels)
}
fn login(u: &Studio, id: String) {
    let g = next();
    u.set_source_busy(true);
    u.set_source_title("连接账号".into());
    u.set_source_note("正在连接…".into());
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let result = (|| -> media::Result<_> {
            let mut source = Session::new(&id)?;
            if source.vfs().is_some_and(|v| v.backend == "directory") {
                let path = rfd::FileDialog::new()
                    .set_title("选择只读目录或已挂载的网络驱动器")
                    .pick_folder()
                    .ok_or("已取消挂载")?;
                let profile = source.attach_directory(&path)?;
                return Ok((source, profile));
            }
            if provider::active(&id)
                .and_then(|p| p.info.provider)
                .is_some_and(|s| s.auth == "qr")
            {
                let begin = source.call("login", "", Value::Null, 0)?;
                let qr = text(&begin["qr"]);
                if !source.validate_qr(qr) {
                    return Err("登录地址不属于已授权来源".into());
                }
                let code = qrcode::QrCode::new(qr.as_bytes())?;
                let _ = weak.upgrade_in_event_loop(move |u| {
                    if current(g) {
                        u.set_source_title("扫码登录".into());
                        u.set_source_auth(true);
                        u.set_source_code(qr_image(code));
                        u.set_source_note("请使用对应的手机 App 扫码登录".into());
                    }
                });
                let started = std::time::Instant::now();
                loop {
                    std::thread::sleep(Duration::from_secs(2));
                    if !current(g) {
                        return Err("已取消".into());
                    }
                    if started.elapsed() > Duration::from_secs(180) {
                        return Err("二维码已过期".into());
                    }
                    let status = source.call("poll", text(&begin["challenge"]), Value::Null, 0)?;
                    if status["authorized"] == true {
                        break;
                    }
                    if status["expired"] == true {
                        return Err("二维码已过期，请重新连接".into());
                    }
                    if status["waiting"] != true {
                        return Err("登录失败".into());
                    }
                    if status["scanned"] == true {
                        let _ = weak.upgrade_in_event_loop(move |u| {
                            if current(g) {
                                u.set_source_title("等待手机授权".into());
                                u.set_source_note("已扫码，正在等待服务确认".into());
                            }
                        });
                    }
                }
            }
            if !current(g) {
                return Err("已取消".into());
            }
            let _ = weak.upgrade_in_event_loop(move |u| {
                if current(g) {
                    u.set_source_auth(false);
                    u.set_source_code(Default::default());
                    u.set_source_note("正在核对账号…".into());
                }
            });
            let profile = source.call("account", "", Value::Null, 0)?;
            Ok((source, profile))
        })()
        .map_err(|e| e.to_string());
        let _ = weak.upgrade_in_event_loop(move |u| {
            if current(g) {
                u.set_source_auth(false);
                u.set_source_code(Default::default());
                match result.and_then(|(s, p)| s.mount(&p).map_err(|e| e.to_string())) {
                    Ok(key) => STATE.with_borrow_mut(|b| enter(&u, b, key)),
                    Err(e) => {
                        u.set_source_title("连接未完成".into());
                        message(&u, &e)
                    }
                }
            }
        });
    });
}
fn enter(u: &Studio, b: &mut Browser, key: String) {
    let Some(s) = provider::session(&key) else {
        return;
    };
    *b = Browser::default();
    u.set_source_open(false);
    u.set_source_mount(key.as_str().into());
    u.set_source_key("".into());
    u.set_source_title(s.name.as_str().into());
    u.set_source_items(Default::default());
    u.set_source_busy(true);
    u.set_source_note("正在读取歌单…".into());
    u.set_page(19);
    APP.with_borrow_mut(|a| sync(u, a));
    sidebar::refresh(u, Some(key))
}
pub fn refresh_sidebar(u: &Studio) {
    // Invalidate the visible view and its outstanding reads on hot unload.
    let mount = u.get_source_mount();
    if !mount.is_empty() && provider::session(&mount).is_none() {
        next();
        u.set_source_mount("".into());
        u.set_source_key("".into());
        u.set_source_items(Default::default());
        u.set_source_actions(Default::default());
        u.set_source_connected(false);
        u.set_source_more(false);
        u.set_source_prev(false);
        u.set_source_nested(false);
        u.set_source_quality("".into());
        u.set_source_question("".into());
        u.set_source_title("音乐来源".into());
        message(u, "来源已断开");
        STATE.with(|state| {
            if let Ok(mut b) = state.try_borrow_mut() {
                *b = Browser::default()
            }
        });
    }
    APP.with_borrow_mut(|a| a.d.prune_online());
    sidebar::refresh(u, None)
}
fn read(s: &Session, l: &Location) -> media::Result<(Vec<Value>, Option<Cursor>, String)> {
    let mut key = l.key.clone();
    let mut p = s.list(&key, &l.pages.current)?;
    if let Some(k) = p["redirect"].as_str() {
        key = k.into();
        p = s.list(&key, &l.pages.current)?;
    }
    let Value::Array(rows) = p["rows"].take() else {
        return Err("来源没有返回可用列表".into());
    };
    let following = l.pages.current.following(&p, rows.len())?;
    if rows.iter().any(|r| {
        !matches!(text(&r["type"]), "track" | "folder" | "playlist")
            || text(&r["title"]).trim().is_empty()
            || text(&r["key"]).is_empty()
            || r["type"] == "track" && !provider::safe_id(text(&r["key"]))
    }) {
        return Err("来源返回了无效的曲目或目录".into());
    }
    let tracks: Vec<_> = rows
        .iter()
        .filter(|r| r["type"] == "track")
        .map(|r| text(&r["key"]))
        .collect();
    if s.allows("favorite") && !tracks.is_empty() {
        let Ok(likes) = s.call("favorites", "", json!(tracks), 0) else {
            return Ok((rows, following, key));
        };
        let Some(liked) = likes["liked"].as_array() else {
            return Ok((rows, following, key));
        };
        for id in tracks {
            s.record(id, liked.iter().any(|k| k == id));
        }
    }
    Ok((rows, following, key))
}
fn load(u: &Studio, b: &mut Browser) {
    let Some(s) = provider::session(&b.mount) else {
        return home(u, b, "");
    };
    let g = next();
    let location = b.location.clone();
    u.set_source_key(location.key.as_str().into());
    u.set_source_busy(true);
    u.set_source_note("正在读取…".into());
    u.set_source_items(Default::default());
    b.rows.clear();
    u.set_source_prev(false);
    u.set_source_more(false);
    u.set_source_connected(true);
    u.set_source_quality(s.quality_title().unwrap_or_default().into());
    u.set_source_nested(!b.parents.is_empty());
    u.set_source_title(location.title.as_str().into());
    let actions = u
        .get_source_links()
        .iter()
        .find(|r| !r.section && r.mount == b.mount && r.key == location.key)
        .unwrap_or_default();
    u.set_source_actions(actions);
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let result = read(&s, &location).map_err(|e| e.to_string());
        let _ = weak.upgrade_in_event_loop(move |u| {
            if current(g)
                && provider::session(&u.get_source_mount())
                    .is_some_and(|live| Arc::ptr_eq(&s, &live))
            {
                match result {
                    Ok((rows, following, key)) => STATE.with_borrow_mut(|b| {
                        b.location.key = key;
                        b.location.pages.next = following;
                        let more = b.location.pages.next.is_some();
                        show(&u, b, rows, more);
                        APP.with_borrow_mut(|a| sync(&u, a));
                    }),
                    Err(e) => message(&u, &e),
                }
            }
        });
    });
}
fn ask(u: &Studio, b: &mut Browser, op: &str, key: &str, value: Value, question: String) {
    b.pending = Some((op.into(), key.into(), value));
    u.set_source_input(matches!(op, "create" | "rename"));
    u.set_source_question(question.into());
}
fn submit(u: &Studio, b: &mut Browser, answer: &str) {
    let Some((op, key, mut value)) = b.pending.take() else {
        return;
    };
    if matches!(op.as_str(), "create" | "rename") {
        if answer.trim().is_empty() || answer.chars().count() > 80 {
            b.pending = Some((op, key, value));
            message(u, "请输入 1 到 80 个字符");
            return;
        }
        value = json!(answer.trim());
    }
    u.set_source_question("".into());
    let Some(s) = provider::session(&b.mount) else {
        return;
    };
    let weak = u.as_weak();
    let g = next();
    u.set_source_busy(true);
    u.set_source_note("正在提交…".into());
    let answer_title = answer.trim().to_owned();
    std::thread::spawn(move || {
        let result = s.call(&op, &key, value, 0).map_err(|e| e.to_string());
        let _ = weak.upgrade_in_event_loop(move |u| {
            if current(g) {
                match result {
                    Ok(v) if v["applied"] == true => STATE.with_borrow_mut(|b| {
                        if matches!(op.as_str(), "create" | "delete" | "subscribe" | "rename") {
                            sidebar::invalidate(&u, &b.mount)
                        }
                        if key == b.location.key {
                            if op == "rename" {
                                b.location.title = answer_title.clone()
                            }
                            if matches!(op.as_str(), "delete" | "subscribe") {
                                u.set_source_actions(Default::default());
                                u.set_source_items(Default::default());
                                b.rows.clear();
                                message(&u, "歌单已移除");
                                return;
                            }
                        }
                        if op == "add"
                            && let Some(parent) = b.parents.pop()
                        {
                            b.location = parent;
                        }
                        load(&u, b)
                    }),
                    Ok(_) => message(&u, "结果未确认，请刷新核对"),
                    Err(e) => message(&u, &e),
                }
            }
        });
    });
}
pub fn favorite(u: &Studio, mount: &str, id: &str) -> media::Result<()> {
    let s = provider::session(mount).ok_or("请先连接音乐来源")?;
    if !s.allows("favorite") {
        return Err("该来源不支持红心".into());
    }
    let id = id.to_owned();
    let weak = u.as_weak();
    let desired = !s.liked(&id);
    let busy = s.begin_favorite(&id, desired);
    if !busy {
        return Err("正在提交红心，请稍候".into());
    }
    std::thread::spawn(move || {
        let result = s.send_favorite(&id, desired).map_err(|e| e.to_string());
        let _ = weak.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                if let Err(ref e) = result {
                    a.d.error = e.clone();
                }
                sync(&u, a)
            });
            STATE.with_borrow_mut(|b| {
                if (u.get_source_open() || u.get_browser() == 19)
                    && provider::session(&b.mount).is_some_and(|now| Arc::ptr_eq(&now, &s))
                {
                    let rows = std::mem::take(&mut b.rows);
                    show(&u, b, rows, u.get_source_more());
                    if let Err(e) = result {
                        message(&u, &e);
                    }
                }
            });
        });
    });
    Ok(())
}
fn songs(mount: &str, rows: &[Value]) -> Vec<media::Track> {
    rows.iter()
        .filter(|r| r["type"] == "track")
        .map(|r| media::Track {
            path: format!("{}{}/{}", provider::PREFIX, mount, text(&r["key"])),
            title: text(&r["title"]).into(),
            artist: text(&r["detail"]).into(),
            album: text(&r["album"]).into(),
            seconds: r["seconds"].as_f64().unwrap_or_default() as f32,
            ..Default::default()
        })
        .collect()
}
pub fn prefetch(u: &Studio, d: &mut Deck) {
    let Some(page) = d.window.request(d.s.cursor, d.s.queue.len(), d.s.mode == 2) else {
        return;
    };
    let Some(session) = provider::session(&page.mount) else {
        d.window.fail();
        return;
    };
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let location = Location {
            key: page.key.clone(),
            pages: Pagination::at(page.cursor.clone()),
            ..Default::default()
        };
        let result = read(&session, &location)
            .map(|(rows, more, _)| (songs(&page.mount, &rows), rows.len(), more))
            .map_err(|e| e.to_string());
        let _ = weak.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                let d = &mut a.d;
                if !d.window.accepts(&page) {
                    return;
                }
                if !provider::session(&page.mount).is_some_and(|s| Arc::ptr_eq(&s, &session)) {
                    d.window.fail();
                    return;
                }
                if let Err(e) = result.and_then(|(tracks, count, more)| {
                    d.extend_source(&page, tracks, count, more)
                        .map_err(|e| e.to_string())
                }) {
                    d.window.fail();
                    d.error = e;
                }
                sync(&u, a);
            })
        });
    });
}
fn play(u: &Studio, b: &Browser, index: usize) -> media::Result<()> {
    let cursor = b.rows[..index]
        .iter()
        .filter(|r| r["type"] == "track")
        .count();
    let tracks = songs(&b.mount, &b.rows);
    APP.with_borrow_mut(|a| -> media::Result<()> {
        a.d.play_source_window(
            tracks,
            cursor,
            Some((&b.mount, &b.location.key, &b.location.pages)),
        )?;
        u.set_source_open(false);
        sync(u, a);
        Ok(())
    })
}
fn handle(u: &Studio, b: &mut Browser, op: &str, i: usize, arg: &str) -> media::Result<()> {
    match op {
        "disconnect" => {
            if let Some(row) = b.rows.get(i).filter(|row| row["type"] == "account") {
                provider::logout(text(&row["key"]));
                refresh_sidebar(u);
                home(u, b, "");
                APP.with_borrow_mut(|a| sync(u, a));
            }
            return Ok(());
        }
        "sidebar" => {
            if let Some(item) = u.get_source_links().row_data(i) {
                sidebar::select(u, b, item)
            }
            return Ok(());
        }
        "close" => {
            next();
            u.set_source_open(false);
            u.set_source_code(Default::default());
            return Ok(());
        }
        "back" => {
            b.pending = None;
            u.set_source_question("".into());
            if let Some(l) = b.parents.pop() {
                b.location = l;
                load(u, b)
            } else if u.get_source_open() {
                next();
                u.set_source_open(false);
            } else {
                u.invoke_action("nav".into(), 7)
            }
            return Ok(());
        }
        "logout" => {
            provider::logout(&b.mount);
            refresh_sidebar(u);
            home(u, b, "");
            APP.with_borrow_mut(|a| sync(u, a));
            return Ok(());
        }
        "open" => {
            home(u, b, "");
            return Ok(());
        }
        _ if u.get_source_busy() => return Ok(()),
        "cancel" => {
            b.pending = None;
            u.set_source_question("".into());
            if b.rows.is_empty() && !b.mount.is_empty() {
                load(u, b)
            }
            return Ok(());
        }
        "confirm" => {
            submit(u, b, arg);
            return Ok(());
        }
        _ if b.pending.is_some() => return Ok(()),
        "rename-current" | "delete-current" | "unsubscribe-current" => {
            let link = u.get_source_actions();
            let (action, value, prompt) = match op {
                "rename-current" if link.rename => (
                    "rename",
                    Value::Null,
                    format!("重命名「{}」", b.location.title),
                ),
                "delete-current" if link.delete => (
                    "delete",
                    Value::Null,
                    format!(
                        "确认从云端删除「{}」？此操作会同步到其他设备。",
                        b.location.title
                    ),
                ),
                "unsubscribe-current" if link.unsubscribe => (
                    "subscribe",
                    json!(false),
                    format!("取消收藏「{}」？", b.location.title),
                ),
                _ => return Err("该来源未提供此操作".into()),
            };
            if link.mount != b.mount || link.key != b.location.key {
                return Err("歌单已变化".into());
            }
            ask(u, b, action, &link.key, value, prompt);
            return Ok(());
        }
        "quality" => {
            let session = provider::session(&b.mount).ok_or("账号已断开")?;
            let weak = u.as_weak();
            let mount = b.mount.clone();
            std::thread::spawn(move || {
                let result = session.cycle_quality().map_err(|e| e.to_string());
                let _ = weak.upgrade_in_event_loop(move |u| {
                    if u.get_source_mount() != mount
                        || !provider::session(&mount).is_some_and(|s| Arc::ptr_eq(&s, &session))
                    {
                        return;
                    }
                    match result {
                        Ok(()) => {
                            u.set_source_quality(
                                session.quality_title().unwrap_or_default().into(),
                            );
                            if !u.get_source_busy() {
                                u.set_source_note("音质将在下次播放时生效".into());
                            }
                        }
                        Err(e) => u.set_source_note(e.into()),
                    }
                });
            });
            return Ok(());
        }
        "refresh" | "prev" | "next" => {
            match op {
                "prev" => b.location.pages.back()?,
                "next" => b.location.pages.advance()?,
                _ => (),
            }
            load(u, b);
            return Ok(());
        }
        _ => (),
    }
    let r = b.rows.get(i).ok_or("列表已改变")?.clone();
    let key = text(&r["key"]);
    let title = text(&r["title"]);
    let target = key;
    match op {
        "select" => match text(&r["type"]) {
            "account" => enter(u, b, key.into()),
            "login" => login(u, key.into()),
            "track" => play(u, b, i)?,
            _ => {
                if let Some(t) = b.location.pick.clone() {
                    ask(
                        u,
                        b,
                        "add",
                        target,
                        json!(t),
                        format!("添加到「{title}」？"),
                    )
                } else {
                    b.parents.push(b.location.clone());
                    b.location = Location {
                        key: key.into(),
                        title: title.into(),
                        ..Default::default()
                    };
                    load(u, b)
                }
            }
        },
        "favorite" => {
            favorite(u, &b.mount, key)?;
            show(u, b, b.rows.clone(), u.get_source_more())
        }
        "pick" => {
            b.parents.push(b.location.clone());
            b.location = Location {
                key: "pick".into(),
                title: "加入歌单".into(),
                pick: Some(key.into()),
                pages: Default::default(),
            };
            load(u, b)
        }
        "remove" => ask(
            u,
            b,
            op,
            &b.location.key.clone(),
            json!(key),
            format!("从当前歌单移出「{title}」？"),
        ),
        "create" => ask(u, b, op, key, Value::Null, "在当前账号新建歌单".into()),
        "rename" => ask(u, b, op, target, Value::Null, format!("重命名「{title}」")),
        "delete" => ask(
            u,
            b,
            op,
            target,
            Value::Null,
            format!("确认从云端删除「{title}」？此操作会同步到其他设备。"),
        ),
        "subscribe" => ask(
            u,
            b,
            op,
            target,
            json!(false),
            format!("取消收藏「{title}」？"),
        ),
        _ => (),
    }
    Ok(())
}
pub fn bind(u: &Studio) {
    let weak = u.as_weak();
    u.on_source_command(move |op, i, arg| {
        if let Some(u) = weak.upgrade() {
            STATE.with_borrow_mut(|b| {
                if let Err(e) = handle(&u, b, &op, i as usize, &arg) {
                    message(&u, &e.to_string())
                }
            });
        }
    });
}
