#![cfg_attr(windows, windows_subsystem = "windows")]
mod player;
mod rows;
mod ui;
#[cfg(feature = "view-tests")]
mod validation;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use player::Player;
use sideb_engine::{
    media::{self, Result},
    platform::{self, Playback, home},
    plugins::{self, Store},
};
use slint::{Color, ComponentHandle, ModelRc, Timer, TimerMode, VecModel};
use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    process::Child,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use ui::{Addon, Player as Window};

struct App {
    player: Player,
    watcher: Option<RecommendedWatcher>,
    generation: Arc<AtomicU64>,
    child: Option<Child>,
    resume: bool,
    art_path: String,
    toast: u64,
}
impl App {
    fn new() -> Self {
        Self {
            player: Player::new(),
            watcher: None,
            generation: Default::default(),
            child: None,
            resume: false,
            art_path: String::new(),
            toast: 0,
        }
    }
    fn notice(&mut self, u: &Window, msg: impl ToString) {
        self.toast = self.toast.wrapping_add(1);
        let id = self.toast;
        u.set_status(msg.to_string().into());
        let w = u.as_weak();
        Timer::single_shot(Duration::from_secs(5), move || {
            if let Some(u) = w.upgrade()
                && APP.with_borrow(|a| a.toast == id)
            {
                u.set_status("".into())
            }
        });
    }
    fn save(&mut self, u: &Window) {
        if let Err(e) = self.player.save() {
            self.notice(u, format!("无法保存播放进度 · {e}"));
        }
    }
    fn progress(&self, u: &Window) {
        let p = &self.player;
        let end = p.track().map(|t| t.seconds).unwrap_or_default();
        u.set_elapsed(player::time(p.state.seconds).into());
        u.set_end(player::time(end).into());
        u.set_pos(if end > 0. {
            (p.state.seconds / end).clamp(0., 1.)
        } else {
            0.
        });
        u.set_playing(p.state.playing);
        u.set_gain(p.state.volume);
    }
    fn display(&mut self, u: &Window) {
        self.progress(u);
        let p = &self.player;
        u.set_current(p.index.map_or(-1, |i| i as i32));
        let t = p.track();
        u.set_title_text(t.map_or("尚未选择歌曲", |t| t.title.as_str()).into());
        u.set_artist(
            t.map(|t| match (t.artist.is_empty(), t.album.is_empty()) {
                (true, true) => "未知艺人".to_owned(),
                (true, false) => t.album.clone(),
                (false, true) => t.artist.clone(),
                _ if t.album == t.title => t.artist.clone(),
                _ => format!("{}  ·  {}", t.artist, t.album),
            })
            .unwrap_or_default()
            .into(),
        );
        let path = p.state.track.clone();
        if path == self.art_path && !path.is_empty() {
            return;
        }
        self.art_path = path.clone();
        u.set_cover(slint::Image::default());
        u.set_wash(Color::from_rgb_u8(244, 239, 244));
        if path.is_empty() {
            return;
        }
        let w = u.as_weak();
        std::thread::spawn(move || {
            let Some(art) = media::cover(&path) else {
                return;
            };
            let avg = image::imageops::thumbnail(&art, 1, 1);
            let c = avg
                .get_pixel(0, 0)
                .0
                .map(|x| (x as f32 * 0.18 + 206.).round() as u8);
            let buffer = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
                art.as_raw(),
                art.width(),
                art.height(),
            );
            let _ = w.upgrade_in_event_loop(move |u| {
                if APP.with_borrow(|a| a.art_path == path) {
                    u.set_cover(slint::Image::from_rgb8(buffer));
                    u.set_wash(Color::from_rgb_u8(c[0], c[1], c[2]));
                }
            });
        });
    }
    fn rows(&self, u: &Window) {
        let p = &self.player;
        let path = Path::new(&p.state.root);
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&p.state.root);
        u.set_folder(name.into());
        u.set_count(p.tracks.len() as i32);
        u.set_songs(ModelRc::new(rows::Rows::new(
            p.tracks.clone(),
            u.get_query().as_str(),
        )));
    }
    fn changed(&mut self, u: &Window, root: String) {
        self.player.change_root(root);
        u.set_query("".into());
        self.resume = false;
        self.save(u);
        self.rows(u);
        self.display(u);
        self.watch(u);
        self.scan(u, false);
    }
    fn scan(&mut self, u: &Window, reset: bool) {
        let id = self.generation.fetch_add(1, Ordering::Relaxed) + 1;
        let generation = self.generation.clone();
        let root = self.player.state.root.clone();
        if root.is_empty() {
            u.set_scanning(false);
            return;
        }
        if !Path::new(&root).is_dir() {
            u.set_scanning(false);
            self.notice(u, "音乐文件夹不可用，请重新选择或连接磁盘");
            return;
        }
        let old = if reset {
            Arc::new(vec![])
        } else {
            self.player.cache()
        };
        u.set_scanning(true);
        let w = u.as_weak();
        std::thread::spawn(move || {
            let Some(index) = player::index(&root, &old, &generation, id) else {
                return;
            };
            let _ = w.upgrade_in_event_loop(move |u| {
                APP.with_borrow_mut(|a| {
                    if generation.load(Ordering::Relaxed) != id {
                        return;
                    }
                    u.set_scanning(false);
                    let same = a.player.state.track.clone();
                    a.player.install(index);
                    if a.resume
                        && a.player.state.track == same
                        && !same.is_empty()
                        && let Err(e) = a.player.toggle()
                    {
                        a.notice(&u, e);
                    }
                    a.resume = false;
                    a.rows(&u);
                    a.display(&u);
                    a.save(&u);
                })
            });
        });
    }
    fn watch(&mut self, u: &Window) {
        let w = u.as_weak();
        let seq = Arc::new(AtomicU64::new(0));
        let Ok(mut watcher) =
            notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
                let Ok(event) = e else { return };
                if event.kind.is_access() {
                    return;
                }
                if event
                    .paths
                    .iter()
                    .any(|p| p.file_name().is_some_and(|x| x == "show-player"))
                {
                    let _ = w.upgrade_in_event_loop(|u| {
                        if APP.with_borrow(|a| a.child.is_none()) {
                            let _ = u.show();
                            u.window().set_minimized(false);
                        } else {
                            let _ = fs::write(home().join("activate"), b"open");
                        }
                    });
                    return;
                }
                if !event.paths.iter().any(|p| {
                    media::supported(p)
                        || p.is_dir()
                        || p.extension().is_none()
                        || matches!(media::extension(p).as_str(), "jpg" | "jpeg" | "png")
                }) {
                    return;
                }
                let ticket = seq.fetch_add(1, Ordering::Relaxed) + 1;
                let seq = seq.clone();
                let _ = w.upgrade_in_event_loop(move |u| {
                    Timer::single_shot(Duration::from_millis(650), move || {
                        if seq.load(Ordering::Relaxed) == ticket {
                            APP.with_borrow_mut(|a| {
                                if a.child.is_none() {
                                    a.art_path.clear();
                                    a.scan(&u, false);
                                }
                            })
                        }
                    });
                });
            })
        else {
            self.notice(u, "自动刷新不可用，仍可手动重新扫描");
            return;
        };
        let _ = watcher.watch(&home(), RecursiveMode::NonRecursive);
        if !self.player.state.root.is_empty()
            && watcher
                .watch(self.player.state.root.as_ref(), RecursiveMode::Recursive)
                .is_err()
        {
            self.notice(u, "当前文件夹无法自动刷新，可手动扫描");
        }
        self.watcher = Some(watcher);
    }

    fn addons(&self, u: &Window, all: &[plugins::Plugin]) {
        let alternative = all
            .iter()
            .find(|p| p.active() && p.info.kind == "frontend")
            .map_or("", |p| p.info.name.as_str());
        u.set_alternative(alternative.into());
        let rows = all
            .iter()
            .map(|p| {
                let info = &p.info;
                let msg = p
                    .problem
                    .replace("frontend 类型的插件", "完整界面插件")
                    .replace("lyrics 类型的插件", "歌词来源插件")
                    .replace("javascript 类型的插件", "JavaScript 引擎");
                Addon {
                    id: info.id.as_str().into(),
                    title: info.name.as_str().into(),
                    kind: info.kind.as_str().into(),
                    version: info.version.as_str().into(),
                    detail: info.description.as_str().into(),
                    problem: msg.into(),
                    enabled: p.enabled,
                    active: p.active(),
                    network: !p.info.domains.is_empty(),
                }
            })
            .collect::<Vec<_>>();
        u.set_addons(ModelRc::new(VecModel::from(rows)));
    }
    fn frontend(&mut self, u: &Window) -> Result<()> {
        if self.child.is_some() || u.get_installing() {
            return Ok(());
        }
        let plugin = plugins::by_kind("frontend").ok_or("请先启用界面插件")?;
        let mut cmd = plugin.command()?;
        let ret = home().join("returned.json");
        if ret.exists() {
            fs::remove_file(ret)?;
        }
        let _ = self.player.tick();
        let playing = self.player.state.playing;
        platform::save_json(&home().join("frontend.json"), &self.player.state)?;
        self.player.stop();
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.save(u);
        match cmd
            .env("SIDEB_WORKER", "1")
            .env("SIDEB_FRONTEND", "1")
            .env("SIDEB_CATALOG", Store::local().catalog)
            .env("SIDEB_HOME", home())
            .spawn()
        {
            Ok(child) => {
                self.child = Some(child);
                self.resume = playing;
                let _ = u.hide();
                Ok(())
            }
            Err(e) => {
                if playing {
                    let _ = self.player.toggle();
                }
                self.scan(u, false);
                Err(e.into())
            }
        }
    }
    fn return_to_player(&mut self, u: &Window) {
        let Some(child) = &mut self.child else { return };
        let Ok(Some(status)) = child.try_wait() else {
            return;
        };
        self.child = None;
        let ret = home().join("returned.json");
        if status.success() && ret.is_file() {
            let mut p = Playback::read(&ret);
            if !p.root.is_empty() && Path::new(&p.root).is_dir() {
                self.resume = p.playing;
                p.playing = false;
                self.player.state = p;
                self.player.index = None;
                u.set_query("".into());
            } else {
                self.resume = false;
            }
            let _ = fs::remove_file(ret);
        } else {
            self.notice(u, "界面插件已退出，已返回基础播放器");
        }
        let _ = u.show();
        self.watch(u);
        self.scan(u, false);
    }
    fn action(&mut self, u: &Window, cmd: &str, n: i32) -> Result<()> {
        match cmd {
            "play" => self.player.toggle()?,
            "step" => self.player.step(n)?,
            "select" => self.player.choose(n as usize, 0.)?,
            "scan" => {
                self.art_path.clear();
                self.scan(u, false);
                return Ok(());
            }
            "open" => return self.frontend(u),
            "dismiss" => {
                u.set_status("".into());
                return Ok(());
            }
            "choose" => {
                let w = u.as_weak();
                let dir = self.player.state.root.clone();
                std::thread::spawn(move || {
                    let mut d = rfd::FileDialog::new().set_title("选择音乐文件夹");
                    if Path::new(&dir).is_dir() {
                        d = d.set_directory(&dir);
                    }
                    if let Some(folder) = d.pick_folder() {
                        let _ = w.upgrade_in_event_loop(move |u| {
                            APP.with_borrow_mut(|a| match folder.into_os_string().into_string() {
                                Ok(root) => a.changed(&u, root),
                                Err(_) => a.notice(&u, "文件夹路径无法读取"),
                            });
                        });
                    }
                });
                return Ok(());
            }
            _ => return Ok(()),
        }
        self.display(u);
        self.save(u);
        Ok(())
    }
}

fn operate(op: &str, id: &str, files: Option<Vec<PathBuf>>) -> Result<String> {
    let store = Store::local();
    match op {
        "install" => {
            let paths = files.or_else(|| {
                let mut picker = rfd::FileDialog::new()
                    .set_title("选择插件包")
                    .add_filter("Side B", &["sbp"]);
                if let Some(folder) = [
                    platform::app_dir().join("Plugins"),
                    platform::app_dir().join("../Plugins"),
                ]
                .iter()
                .find(|path| path.is_dir())
                {
                    picker = picker.set_directory(folder);
                }
                picker.pick_files()
            });
            let Some(paths) = paths else {
                return Ok(String::new());
            };
            let mut count = 0;
            let mut failed = vec![];
            for path in paths {
                match store.install(&path) {
                    Ok(_) => count += 1,
                    Err(e) => failed.push(e.to_string()),
                }
            }
            if !failed.is_empty() {
                return Ok(format!(
                    "已安装 {count} 个，{} 个失败 · {}",
                    failed.len(),
                    failed[0]
                ));
            }
            Ok(format!("已安装 {count} 个插件，请按需启用"))
        }
        "on" | "off" => {
            store.enable(id, op == "on")?;
            Ok(String::new())
        }
        "remove" => {
            store.uninstall(id)?;
            Ok("已移除插件".into())
        }
        _ => Err("未知操作".into()),
    }
}

fn permissions(u: &Window, id: &str, all: &[plugins::Plugin]) {
    if let Some(plugin) = all
        .iter()
        .find(|p| p.info.id == id && !p.info.domains.is_empty())
    {
        let grants = plugin.grants();
        let entries = plugin
            .info
            .domains
            .iter()
            .map(|host| ui::Access {
                host: host.as_str().into(),
                granted: grants.contains(host),
            })
            .collect::<Vec<_>>();
        u.set_domains(ModelRc::new(VecModel::from(entries)));
        u.set_inspector(id.into());
        u.set_inspecting(format!("{} · 联网权限", plugin.info.name).into());
    } else {
        u.set_inspector("".into());
    }
}

fn manage(u: &Window, op: String, id: String, files: Option<Vec<PathBuf>>) {
    if u.get_installing() {
        return;
    }
    if op == "domains" {
        permissions(u, &id, &plugins::current());
        return;
    }
    let editing = u.get_inspector().to_string();
    u.set_installing(true);
    let w = u.as_weak();
    std::thread::spawn(move || {
        let decoders = |p: &[plugins::Plugin]| {
            p.iter()
                .filter(|p| p.active() && p.info.kind == "decoder")
                .map(|p| (p.info.id.clone(), p.info.version.clone()))
                .collect::<Vec<_>>()
        };
        let prev = decoders(&plugins::current());
        let msg = if matches!(op.as_str(), "grant" | "revoke") {
            Store::local()
                .permit(&editing, &id, op == "grant")
                .map(|_| String::new())
        } else {
            operate(&op, &id, files)
        }
        .unwrap_or_else(|e| e.to_string());
        let all = plugins::refresh();
        let changed = decoders(&all) != prev;
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                a.addons(&u, &all);
                if !u.get_inspector().is_empty() {
                    permissions(&u, &u.get_inspector(), &all);
                }
                u.set_installing(false);
                if !msg.is_empty() {
                    a.notice(&u, msg);
                }
                if changed {
                    if let Some(t) = a.player.track()
                        && !media::supported(t.path.as_ref())
                    {
                        a.player.stop();
                    }
                    a.scan(&u, true)
                }
            })
        });
    });
}

thread_local! {static APP:RefCell<App>=RefCell::new(App::new());}

fn main() -> Result<()> {
    fs::create_dir_all(home())?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(home().join("player.lock"))?;
    match lock.try_lock() {
        Ok(()) => (),
        Err(fs::TryLockError::WouldBlock) => {
            fs::write(home().join("show-player"), b"show")?;
            return Ok(());
        }
        Err(fs::TryLockError::Error(e)) => return Err(e.into()),
    }
    let u = Window::new()?;
    u.set_manual_path(cfg!(target_os = "linux"));
    let w = u.as_weak();
    u.on_submit_path(move |s| {
        let u = w.unwrap();
        let name = s.trim().trim_matches('"');
        let path = PathBuf::from(name);
        let err = if !path.is_absolute() {
            "请输入完整路径"
        } else if u.get_manager() {
            if path.is_file() && media::extension(&path) == "sbp" {
                u.set_entering(false);
                manage(&u, "install".into(), String::new(), Some(vec![path]));
                return;
            }
            "请指定存在的 .sbp 文件"
        } else {
            if path.is_dir() {
                u.set_entering(false);
                APP.with_borrow_mut(|a| a.changed(&u, name.to_string()));
                return;
            }
            "找不到音乐文件夹，请检查路径"
        };
        APP.with_borrow_mut(|a| a.notice(&u, err));
    });
    let w = u.as_weak();
    u.on_act(move |k, n| {
        let u = w.unwrap();
        APP.with_borrow_mut(|a| {
            if let Err(e) = a.action(&u, &k, n) {
                a.notice(&u, e)
            }
        });
    });
    let w = u.as_weak();
    u.on_manage(move |op, id| manage(&w.unwrap(), op.to_string(), id.to_string(), None));
    let w = u.as_weak();
    u.on_find(move |_| APP.with_borrow(|a| a.rows(&w.unwrap())));
    let w = u.as_weak();
    u.on_adjust(move |k, v| {
        let u = w.unwrap();
        APP.with_borrow_mut(|a| {
            if k == "volume" {
                a.player.volume(v);
            } else if let Err(e) = a.player.seek(v) {
                a.notice(&u, e)
            }
            a.progress(&u);
        });
    });
    u.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
    APP.with_borrow_mut(|a| {
        a.rows(&u);
        a.display(&u);
        a.addons(&u, &plugins::current());
        a.watch(&u);
        a.scan(&u, false);
    });
    let timer = Timer::default();
    let w = u.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(220), move || {
        let Some(u) = w.upgrade() else { return };
        APP.with_borrow_mut(|a| {
            if a.child.is_some() {
                a.return_to_player(&u);
                return;
            }
            if !a.player.state.playing {
                return;
            }
            match a.player.tick() {
                Ok(true) => {
                    a.display(&u);
                    a.save(&u);
                }
                Ok(false) => a.progress(&u),
                Err(e) => {
                    a.progress(&u);
                    a.notice(&u, e);
                }
            }
        });
    });
    let periodic = Timer::default();
    let w = u.as_weak();
    periodic.start(TimerMode::Repeated, Duration::from_secs(15), move || {
        if let Some(u) = w.upgrade() {
            APP.with_borrow_mut(|a| {
                if a.player.state.playing {
                    a.save(&u);
                }
            });
        }
    });
    u.show()?;
    #[cfg(feature = "view-tests")]
    validation::start(&u);
    slint::run_event_loop_until_quit()?;
    APP.with_borrow_mut(|a| {
        a.watcher = None;
        a.player.stop();
        let _ = a.player.save();
    });
    Ok(())
}
