#![windows_subsystem = "windows"]
mod ui;
use side_b::scripts;
use side_b::{deck::*, jewel, media};
use slint::{
    ComponentHandle, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel,
};
use std::{cell::RefCell, rc::Rc, sync::atomic::Ordering, time::Duration};
use ui::*;
struct App {
    d: Deck,
    photo: Option<image::RgbImage>,
    key: Option<usize>,
    xy: (f32, f32),
    scanning: bool,
    watch: Option<notify::RecommendedWatcher>,
    generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    previous: slint::LogicalSize,
}
thread_local! {static APP:RefCell<App>=RefCell::new(App{d:Deck::new(),photo:None,key:None,xy:(0.,0.),scanning:false,watch:None,generation:Default::default(),previous:slint::LogicalSize::new(1120.,690.)});}
fn draw(u: &Studio, a: &App) {
    let raw = jewel::render(a.photo.as_ref(), a.xy.0, a.xy.1);
    let buf =
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(raw.as_raw(), jewel::SIZE, jewel::SIZE);
    u.set_cover(slint::Image::from_rgba8(buf))
}
fn progress(u: &Studio, d: &Deck) {
    let end = d.current().map(|i| d.tracks[i].seconds).unwrap_or(0.);
    u.set_timing(format!("{}  /  {}", clock(d.s.pos), clock(end)).into());
    u.set_position((d.s.pos / end.max(1.)).min(1.));
    u.set_playing(d.playing());
    let n = d
        .lines
        .partition_point(|x| x.0 <= d.s.pos + d.s.lyric_offset as f32 / 1000.);
    u.set_lyric(
        if n == 0 {
            if d.lines.is_empty() {
                "纯音乐   /   暂无同名 LRC"
            } else {
                "···"
            }
        } else {
            &d.lines[n - 1].1
        }
        .into(),
    );
    u.set_adjacent(d.lines.get(n).map(|x| x.1.as_str()).unwrap_or("").into())
}
fn sync(u: &Studio, a: &mut App) {
    let d = &a.d;
    let mut rows = vec![];
    if !d.view.is_empty() {
        for j in -2..4i32 {
            let idx = (d.focus as i32 + j).rem_euclid(d.view.len() as i32) as usize;
            if d.view.len() < 6
                && (d.focus as i32 + j < 0 || d.focus as i32 + j >= d.view.len() as i32)
            {
                continue;
            }
            let t = &d.tracks[d.view[idx]];
            rows.push(Row {
                num: format!("{:02}", idx + 1).into(),
                title: t.title.as_str().into(),
                artist: t.artist.as_str().into(),
                sub: format!(
                    "{}  ·  {}",
                    clock(t.seconds),
                    t.path
                        .rsplit('.')
                        .next()
                        .unwrap_or_default()
                        .to_ascii_uppercase()
                )
                .into(),
                idx: idx as i32,
                selected: j == 0,
            })
        }
    }
    u.set_songs(ModelRc::new(VecModel::from(rows)));
    u.set_group(d.kind.as_str().into());
    u.set_count(
        format!(
            "{:03}  /  {:03}",
            if d.view.is_empty() { 0 } else { d.focus + 1 },
            d.view.len()
        )
        .into(),
    );
    u.set_lists(ModelRc::new(VecModel::from(
        LISTS
            .iter()
            .copied()
            .chain(d.s.lists.keys().filter(|k| *k != FAV).map(String::as_str))
            .chain(d.s.rules.keys().map(String::as_str))
            .map(slint::SharedString::from)
            .collect::<Vec<_>>(),
    )));
    u.set_eq(ModelRc::new(VecModel::from(d.s.eq.to_vec())));
    u.set_chosen(d.effect.as_deref().unwrap_or("").into());
    u.set_status(
        if a.scanning {
            "扫描本地音乐…"
        } else {
            &d.error
        }
        .into(),
    );
    u.set_device(d.s.device.as_str().into());
    u.set_speed(format!("{:.2} ×", d.speed()).into());
    u.set_delay(format!("{} ms", d.s.lyric_offset).into());
    u.set_mode(["列表循环", "单曲循环", "随机播放"][d.s.mode].into());
    u.set_volume(d.s.volume);
    let view = d.preview().map(|i| &d.tracks[i]);
    let actual = d.current().map(|i| &d.tracks[i]);
    u.set_actual(
        actual
            .map(|t| t.title.as_str())
            .unwrap_or("SIDE B    /    READY")
            .into(),
    );
    u.set_actual_sub(actual.map(label).unwrap_or_default().into());
    u.set_current(view.map(|t| t.title.as_str()).unwrap_or("SIDE B").into());
    u.set_artist(view.map(label).unwrap_or_default().into());
    u.set_favorite(
        d.s.lists
            .get(FAV)
            .is_some_and(|l| d.preview().is_some_and(|i| l.contains(&i))),
    );
    progress(u, d);
    let key = if u.get_page() == 2 {
        d.current()
    } else {
        d.preview()
    };
    if a.key != key {
        a.key = key;
        let generation = a.generation.clone();
        let id = generation.fetch_add(1, Ordering::Relaxed) + 1;
        let path = key.map(|i| d.tracks[i].path.clone());
        if let Some(path) = path {
            let w = u.as_weak();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(24));
                if generation.load(Ordering::Relaxed) != id {
                    return;
                }
                let pic = media::cover(&path);
                let _ = w.upgrade_in_event_loop(move |u| {
                    APP.with_borrow_mut(|a| {
                        if a.key == key && a.generation.load(Ordering::Relaxed) == id {
                            a.photo = pic;
                            draw(&u, a)
                        }
                    })
                });
            });
        } else {
            a.photo = None;
            draw(u, a)
        }
    }
}
fn watch(u: &Studio, a: &mut App) {
    use notify::{RecursiveMode, Watcher};
    let weak = u.as_weak();
    let timer = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    if let Ok(mut watcher) =
        notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
            let Ok(event) = ev else { return };
            if event.kind.is_access() {
                return;
            }
            if event
                .paths
                .iter()
                .any(|p| p.file_name().is_some_and(|n| n == "activate"))
            {
                let _ = weak.upgrade_in_event_loop(|u| dispatch(&u, "open", 0));
                return;
            }
            if !event.paths.iter().any(|p| {
                p.extension().is_some_and(|x| {
                    matches!(
                        x.to_string_lossy().to_lowercase().as_str(),
                        "mp3"
                            | "flac"
                            | "ncm"
                            | "wav"
                            | "ogg"
                            | "m4a"
                            | "opus"
                            | "aac"
                            | "wma"
                            | "wv"
                            | "aiff"
                            | "ape"
                            | "lrc"
                    )
                })
            }) {
                return;
            }
            let latest = timer.clone();
            let id = timer.fetch_add(1, Ordering::Relaxed) + 1;
            let _ = weak.upgrade_in_event_loop(move |u| {
                Timer::single_shot(Duration::from_millis(900), move || {
                    if latest.load(Ordering::Relaxed) == id {
                        APP.with_borrow_mut(|a| rescan(&u, a))
                    }
                });
            });
        })
    {
        let _ = watcher.watch(&home(), RecursiveMode::NonRecursive);
        for p in &a.d.s.roots {
            let _ = watcher.watch(p.as_ref(), RecursiveMode::Recursive);
        }
        a.watch = Some(watcher)
    }
}
fn rescan(u: &Studio, a: &mut App) {
    if a.scanning {
        return;
    }
    a.scanning = true;
    let w = u.as_weak();
    let roots = a.d.s.roots.clone();
    let old = a.d.tracks.clone();
    std::thread::spawn(move || {
        let data = scan(roots, old);
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                a.scanning = false;
                a.d.install(data);
                sync(&u, a);
            })
        });
    });
}
fn folder(u: &Studio, mode: String) {
    let w = u.as_weak();
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        let picker = match mode.as_str() {
            "import" => {
                "$d=New-Object Windows.Forms.OpenFileDialog; $d.Filter='Playlists|*.m3u;*.m3u8;*.pls'; $prop='FileName'"
            }
            "export" => {
                "$d=New-Object Windows.Forms.SaveFileDialog; $d.Filter='M3U8|*.m3u8'; $prop='FileName'"
            }
            _ => "$d=New-Object Windows.Forms.FolderBrowserDialog; $prop='SelectedPath'",
        };
        if let Ok(o)=std::process::Command::new("powershell.exe").creation_flags(0x08000000).args(["-NoProfile","-STA","-Command",&format!(r#"Add-Type -AssemblyName System.Windows.Forms; [Console]::OutputEncoding=[Text.Encoding]::UTF8; {picker}; if($d.ShowDialog() -eq 'OK'){{[Console]::Write($d.$prop)}}"#)]).output(){
 let p=String::from_utf8_lossy(&o.stdout).trim().to_owned();
 if !p.is_empty()&&mode!="folder"{let _=w.upgrade_in_event_loop(move|u|APP.with_borrow_mut(|a|{let r=if mode=="import"{a.d.import(p.as_ref())}else{a.d.export(p.as_ref())};a.d.error=match r{Ok(())=>"歌单操作完成".into(),Err(e)=>e.to_string()};sync(&u,a)}));}
 else if std::path::Path::new(&p).is_dir(){let _=w.upgrade_in_event_loop(move|u|APP.with_borrow_mut(|a|{if !a.d.s.roots.contains(&p){a.d.s.roots.push(p);watch(&u,a)}rescan(&u,a);sync(&u,a)}));}
 }
    });
}
fn dispatch(u: &Studio, k: &str, n: i32) {
    APP.with_borrow_mut(|a| {
        a.d.error.clear();
        match k {
            "full" => u.window().set_fullscreen(!u.window().is_fullscreen()),
            "page" => {
                if n != 2 {
                    u.window().set_fullscreen(false)
                }
                if n == 8 {
                    u.set_devices(ModelRc::new(VecModel::from(
                        side_b::audio::outputs()
                            .into_iter()
                            .map(slint::SharedString::from)
                            .collect::<Vec<_>>(),
                    )));
                }
                let prev = u.get_page();
                u.set_page(n);
                if n == 7 {
                    u.set_effects(ModelRc::new(VecModel::from(
                        side_b::fx::catalog()
                            .into_iter()
                            .map(slint::SharedString::from)
                            .collect::<Vec<_>>(),
                    )));
                }
                if n == 6 {
                    u.set_scripts(ModelRc::new(VecModel::from(
                        scripts::available()
                            .into_iter()
                            .map(slint::SharedString::from)
                            .collect::<Vec<_>>(),
                    )));
                }
                if n == 4 {
                    a.previous = u.window().size().to_logical(u.window().scale_factor());
                    u.window().set_size(slint::LogicalSize::new(540., 146.))
                } else if prev == 4 {
                    u.window().set_size(a.previous)
                }
            }
            "folder" => folder(u, k.into()),
            "scan" => rescan(u, a),
            "quit" => {
                a.d.save();
                let _ = slint::quit_event_loop();
                return;
            }
            "open" => {
                let _ = u.show();
                u.window().set_minimized(false);
            }
            "eq" | "flat" => {
                if k == "flat" {
                    a.d.s.eq = [0; 10]
                } else {
                    a.d.s.eq[n as usize / 100] = 12 - n % 100
                }
                for (g, v) in a.d.gains.iter().zip(a.d.s.eq) {
                    g.store(v, Ordering::Relaxed)
                }
            }
            "step" => {
                if !a.d.view.is_empty() {
                    a.d.browse(n)
                }
            }
            _ => {
                let r = if k == "enter" {
                    a.d.play_view(a.d.focus)
                } else {
                    a.d.action(k, n)
                };
                if let Err(e) = r {
                    a.d.error = e.to_string()
                }
            }
        }
        sync(u, a)
    })
}
fn tray(u: &Studio) -> Option<tray_icon::TrayIcon> {
    use tray_icon::{menu::*, *};
    let menu = Menu::new();
    for (k, v) in [
        ("open", "打开 SIDE B"),
        ("toggle", "播放 / 暂停"),
        ("prev", "上一首"),
        ("next", "下一首"),
        ("quit", "退出"),
    ] {
        menu.append(&MenuItem::with_id(k, v, true, None)).ok()?;
    }
    let mut pixels = vec![];
    for y in 0..32 {
        for x in 0..32 {
            pixels.extend_from_slice(
                if (7..12).contains(&x) && (5..27).contains(&y)
                    || ((x - 15i32).pow(2) + (y - 11i32).pow(2) < 60
                        || (x - 16i32).pow(2) + (y - 21i32).pow(2) < 55)
                        && x >= 12
                        && (!(14..19).contains(&x)
                            || !(9..13).contains(&y) && !(19..23).contains(&y))
                {
                    &[255, 248, 214, 255]
                } else {
                    &[255, 68, 113, 255]
                },
            )
        }
    }
    let icon = tray_icon::Icon::from_rgba(pixels, 32, 32).ok()?;
    let tr = TrayIconBuilder::new()
        .with_tooltip("SIDE B")
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .build()
        .ok()?;
    let w = u.as_weak();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        let _ = w.upgrade_in_event_loop(move |u| {
            if e.id.0 == "prev" {
                dispatch(&u, "next", -1)
            } else {
                dispatch(&u, &e.id.0, 1)
            }
        });
    }));
    Some(tr)
}
fn shortcuts(u: &Studio) -> Option<global_hotkey::GlobalHotKeyManager> {
    use global_hotkey::{hotkey::*, *};
    let manager = GlobalHotKeyManager::new().ok()?;
    let mut ids = vec![];
    for (code, step) in [(Code::KeyJ, -1), (Code::KeyK, 0), (Code::KeyL, 1)] {
        let key = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
        if manager.register(key).is_ok() {
            ids.push((key.id(), step));
        }
    }
    let w = u.as_weak();
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state == HotKeyState::Pressed {
            if let Some(&(_, step)) = ids.iter().find(|v| v.0 == e.id) {
                let _ = w.upgrade_in_event_loop(move |u| {
                    dispatch(&u, if step == 0 { "toggle" } else { "next" }, step)
                });
            }
        }
    }));
    Some(manager)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(home().join("instance.lock"))?;
    match lock.try_lock() {
        Ok(()) => (),
        Err(std::fs::TryLockError::WouldBlock) => {
            std::fs::write(home().join("activate"), "show")?;
            return Ok(());
        }
        Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    let u = Studio::new()?;
    let test = std::env::args().any(|x| x == "--snapshot" || x == "--bench");
    if std::env::var_os("SIDEB_HOME").is_some() && std::env::args().any(|x| x == "--selfcheck") {
        let w = u.as_weak();
        Timer::single_shot(Duration::from_millis(1100), move || {
            let u = w.unwrap();
            u.invoke_action("step".into(), 1);
            u.invoke_named("save".into(), "Test list".into());
            u.invoke_named("list".into(), "Test list".into());
            assert_eq!(u.get_songs().row_count(), 1);
            u.invoke_named("list".into(), ALL.into());
            u.invoke_named("search".into(), "ext:ncm".into());
            assert_eq!(u.get_count().as_str(), "001  /  033");
            u.invoke_named("search".into(), "".into());
            u.invoke_action("eq".into(), 502);
            u.invoke_action("flat".into(), 0);
            for i in [1, 2, 3, 4, 5, 6, 7, 8, 0] {
                u.invoke_action("page".into(), i);
                assert_eq!(u.get_page(), i)
            }
            APP.with_borrow_mut(|a| a.d.volume(0.));
            u.invoke_action("enter".into(), 0);
            let _ = u.hide();
            let h = u.as_weak();
            Timer::single_shot(Duration::from_millis(2600), move || {
                let u = h.unwrap();
                APP.with_borrow(|a| assert!(a.d.playing() && a.d.s.pos > 1.));
                u.invoke_action("open".into(), 0);
                u.invoke_action("toggle".into(), 0);
                u.invoke_action("quit".into(), 0);
            });
        });
    }
    let _hot = if test { None } else { shortcuts(&u) };
    let tr = if test { None } else { tray(&u) };
    if tr.is_some() {
        let w = u.as_weak();
        u.window().on_close_requested(move || {
            if let Some(u) = w.upgrade() {
                let _ = u.hide();
            }
            slint::CloseRequestResponse::KeepWindowShown
        });
    }
    let w = u.as_weak();
    let motion = Rc::new(Timer::default());
    u.on_action(move |k, n| {
        let u = w.unwrap();
        dispatch(&u, &k, n);
        if k == "step" && !u.get_reduced() && u.get_songs().row_count() == 6 {
            u.set_direction(n);
            u.set_shift(n as f32);
            u.set_sweep(0.);
            let now = std::time::Instant::now();
            let h = u.as_weak();
            let weak = Rc::downgrade(&motion);
            motion.start(TimerMode::Repeated, Duration::from_millis(8), move || {
                let t = (now.elapsed().as_secs_f32() / 0.22).min(1.);
                h.unwrap().set_shift(n as f32 * (1. - t).powi(3));
                h.unwrap().set_sweep(1. - (1. - (t * 1.25).min(1.)).powi(2));
                if t == 1. {
                    if let Some(timer) = weak.upgrade() {
                        timer.stop()
                    }
                }
            });
        }
    });
    let w = u.as_weak();
    u.on_named(move |k, name| {
        APP.with_borrow_mut(|a| {
            let u = w.unwrap();
            a.d.error.clear();
            match k.as_str() {
                "device" => {
                    a.d.s.device = name.into();
                    a.d.save()
                }
                "effect" => {
                    a.d.effect = (!name.is_empty()).then(|| name.to_string());
                    u.set_chosen(name);
                }
                "script" => {
                    let w = u.as_weak();
                    let ctx = scripts::context(&a.d);
                    let name = name.to_string();
                    a.d.error = "运行隔离脚本…".into();
                    std::thread::spawn(move || {
                        let r = scripts::run(&name, &ctx);
                        let _ = w.upgrade_in_event_loop(move |u| {
                            APP.with_borrow_mut(|a| {
                                if let Err(e) = r.and_then(|reply| {
                                    reply.apply(&mut a.d).map_err(|e| e.to_string())
                                }) {
                                    a.d.error = e
                                }
                                u.set_query(a.d.query.as_str().into());
                                sync(&u, a)
                            })
                        });
                    });
                }
                "search" => {
                    a.d.query = name.into();
                    a.d.focus = 0;
                    a.d.refresh()
                }
                "list" => {
                    a.d.select(&name);
                    u.set_target(if LISTS.contains(&name.as_str()) {
                        "".into()
                    } else {
                        name
                    })
                }
                "remove" => a.d.edit(&name, true),
                "save" => {
                    if name.trim().is_empty() {
                        a.d.error = "请先输入歌单名".into()
                    } else {
                        a.d.edit(&name, false)
                    }
                }
                "import" | "export" => folder(&u, k.into()),
                _ => {
                    if let Err(e) = a.d.arrange(&k, &name) {
                        a.d.error = e.to_string()
                    }
                }
            }
            sync(&u, a)
        })
    });
    let w = u.as_weak();
    u.on_point(move |x, y| {
        APP.with_borrow_mut(|a| {
            if (a.xy.0 - x).abs() + (a.xy.1 - y).abs() > 0.007 {
                a.xy = (x, y);
                draw(&w.unwrap(), a)
            }
        })
    });
    APP.with_borrow_mut(|a| {
        draw(&u, a);
        sync(&u, a);
        if a.d.tracks.is_empty() && !a.d.s.roots.is_empty() {
            rescan(&u, a)
        }
    });
    if !test {
        let weak = u.as_weak();
        Timer::single_shot(Duration::from_millis(650), move || {
            let u = weak.unwrap();
            APP.with_borrow_mut(|a| {
                watch(&u, a);
                if !a.d.s.roots.is_empty() {
                    rescan(&u, a)
                }
            })
        });
    }
    let timer = Timer::default();
    let w = u.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(300), move || {
        APP.with_borrow_mut(|a| {
            if a.d.playing() {
                let before = a.d.current();
                if let Err(e) = a.d.tick() {
                    a.d.error = e.to_string()
                }
                if before != a.d.current() || !a.d.error.is_empty() {
                    sync(&w.unwrap(), a)
                } else if w.unwrap().window().is_visible() {
                    progress(&w.unwrap(), &a.d)
                }
            }
        })
    });
    u.show()?;
    if std::env::args().any(|x| x == "--bench") {
        Timer::single_shot(Duration::from_millis(1), || {
            let _ = std::fs::write(home().join("ready"), "ok");
        });
        Timer::single_shot(Duration::from_millis(2250), || {
            let _ = slint::quit_event_loop();
        });
    }
    if std::env::args().any(|x| x == "--snapshot") {
        let w = u.as_weak();
        Timer::single_shot(Duration::from_millis(1800), move || {
            let u = w.unwrap();
            for i in [0, 1, 2, 3, 5, 6, 7] {
                if i == 6 {
                    dispatch(&u, "page", 0);
                    u.set_drawer(true)
                } else if i == 7 {
                    u.set_drawer(false);
                    u.invoke_point(0.85, -0.6)
                } else {
                    dispatch(&u, "page", i);
                }
                if i >= 6 {
                    APP.with_borrow_mut(|a| {
                        if let Some(k) = a.key {
                            a.photo = media::cover(&a.d.tracks[k].path);
                            draw(&u, a)
                        }
                    })
                }
                if let Ok(img) = u.window().take_snapshot() {
                    let _ = image::save_buffer(
                        format!("out/scene{i}.png"),
                        img.as_bytes(),
                        img.width(),
                        img.height(),
                        image::ColorType::Rgba8,
                    );
                }
            }
            let _ = slint::quit_event_loop();
        })
    }
    let result = slint::run_event_loop_until_quit();
    APP.with_borrow_mut(|a| {
        a.watch = None;
        a.d.audio = None;
        a.d.save()
    });
    result?;
    Ok(())
}
