#![windows_subsystem = "windows"]
mod cadence;
mod commands;
mod drop_files;
mod essentials;
mod extensions;
mod github;
mod glass;
mod hooks;
mod library_ui;
mod listen;
mod market;
mod preferences;
#[cfg(windows)]
mod resize_win;
mod updates;

mod source_ui;
mod ui;
#[cfg(feature = "view-tests")]
mod validation;
use side_b::{deck::*, media};
use side_b::{
    platform::{self, Playback},
    plugins, scripts,
};
use slint::{ComponentHandle, Model, ModelRc, SharedPixelBuffer, Timer, TimerMode, VecModel};
use std::{cell::RefCell, sync::atomic::Ordering, time::Duration};
use ui::*;
struct App {
    d: Deck,
    shelf: library_ui::Shelf,
    files: source_ui::Files,
    playlist_paths: Vec<String>,
    scanning: bool,
    rescan_pending: bool,
    pending: Option<Playback>,
    watch: Option<notify::RecommendedWatcher>,
    settings_from: i32,
    mini_from: i32,
    previous: slint::LogicalSize,
    return_zoomed: bool,
    listening: bool,
    retire: Timer,
    #[cfg(windows)]
    reclaim: Timer,
}
thread_local! {static APP:RefCell<App>=RefCell::new(App{d:Deck::new(),shelf:Default::default(),files:Default::default(),playlist_paths:Vec::new(),pending:None,scanning:false,rescan_pending:false,watch:None,mini_from:12,settings_from:12,return_zoomed:false,listening:false,retire:Timer::default(),#[cfg(windows)] reclaim:Timer::default(),previous:slint::LogicalSize::new(1180.,758.)});}
fn progress(u: &Studio, d: &Deck) {
    let end = d
        .current()
        .or(d.preview())
        .map(|i| d.tracks[i].seconds)
        .unwrap_or(0.);
    listen::time_labels(u, d, d.playback_time(), end);
}
#[cfg(windows)]
fn reclaim_unused_heap() {
    std::thread::spawn(|| {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn HeapSetInformation(
                heap: *mut std::ffi::c_void,
                class: i32,
                info: *mut u32,
                len: usize,
            ) -> i32;
        }
        let mut options = [1_u32, 0];
        // HEAP_OPTIMIZE_RESOURCES_INFORMATION v1, flags=0, all process heaps.
        unsafe {
            HeapSetInformation(
                std::ptr::null_mut(),
                3,
                options.as_mut_ptr(),
                std::mem::size_of_val(&options),
            );
        }
    });
}

fn sync(u: &Studio, a: &mut App) {
    if u.get_page() != 2 {
        u.set_browser(u.get_page());
    }
    if u.get_panel() {
        let jump = u.get_cursor() != a.d.s.cursor as i32
            || u.get_queue_count() != a.d.s.queue.len() as i32;
        library_ui::queue(u, a, jump);
    }
    source_ui::update(u, a);
    let d = &a.d;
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
    u.set_translation(!d.s.hide_translation);
    u.set_crisp(d.s.clear_lyrics);
    u.set_zoom(d.s.lyric_zoom);
    if u.get_page() == 16 {
        u.set_tracks(d.tracks.iter().filter(|t| !t.offline).count() as i32);
    }
    u.set_preset(preferences::preset(&d.s.eq));
    u.set_eq(ModelRc::new(VecModel::from(d.s.eq.to_vec())));
    u.set_chosen(d.effect.as_deref().unwrap_or("").into());
    u.set_status(
        if a.files.copying.is_some() {
            &a.files.status
        } else if a.scanning {
            "扫描本地音乐…"
        } else {
            &d.error
        }
        .into(),
    );
    u.set_folders_collapsed(d.s.folders_collapsed);
    u.set_playlists_collapsed(d.s.playlists_collapsed);
    u.set_flow(d.s.flow.clamp(-2, 1) as i32);
    u.set_lyric_directory(d.s.lyric_directory.as_str().into());
    u.set_device(d.s.device.as_str().into());
    u.set_speed(format!("{:.2} ×", d.speed()).into());
    u.set_delay(format!("{} ms", d.s.lyric_offset).into());
    u.set_mode(["列表循环", "单曲循环", "随机播放", "顺序播放"][d.s.mode.min(3)].into());
    u.set_volume(d.s.volume);
    let view = d.preview().map(|i| &d.tracks[i]);
    let actual = d.current().or(d.preview()).map(|i| &d.tracks[i]);
    u.set_actual(
        actual
            .map(|t| t.title.as_str())
            .unwrap_or("未在播放")
            .into(),
    );
    u.set_actual_sub(actual.map(label).unwrap_or_default().into());
    u.set_current(view.map(|t| t.title.as_str()).unwrap_or("Side B").into());
    u.set_artist(view.map(label).unwrap_or_default().into());
    u.set_favorite(
        d.s.lists
            .get(FAV)
            .is_some_and(|l| d.preview().is_some_and(|i| l.contains(&i))),
    );
    progress(u, d);
    library_ui::rebuild(u, a);
    listen::sync(u, &mut a.d);
    // Coalesce fast reversals. Schedule once per actual view change,
    // including keyboard navigation and switching to the compact player.
    let listening = u.get_page() == 2;
    if listening != a.listening {
        a.listening = listening;
        #[cfg(windows)]
        if !listening {
            i_slint_renderer_skia::flow::returning();
        }
        a.retire.stop();
        {
            let weak = u.as_weak();
            a.retire.start(
                TimerMode::SingleShot,
                Duration::from_millis(630),
                move || {
                    if let Some(u) = weak.upgrade()
                        && (u.get_page() == 2) == listening
                        && (!listening || !u.get_underlay())
                    {
                        i_slint_renderer_skia::flow::retire_layers();
                        u.window().request_redraw();
                    }
                },
            );
        }
        #[cfg(windows)]
        a.reclaim.start(
            TimerMode::SingleShot,
            Duration::from_millis(3500),
            reclaim_unused_heap,
        );
    }
    hooks::notify(u, &a.d, None);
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
                media::supported(p)
                    || p.is_dir()
                    || plugins::current().iter().any(|plugin| {
                        plugin.active()
                            && plugin.info.suffixes.iter().any(|s| {
                                p.to_string_lossy()
                                    .to_lowercase()
                                    .ends_with(&format!(".{s}"))
                            })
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
        if !a.d.s.lyric_directory.is_empty() {
            let _ = watcher.watch(a.d.s.lyric_directory.as_ref(), RecursiveMode::Recursive);
        }
        a.watch = Some(watcher)
    }
}
fn rescan(u: &Studio, a: &mut App) {
    if a.files.copying.is_some() {
        return;
    }
    if a.scanning {
        a.rescan_pending = true;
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
                if std::mem::take(&mut a.rescan_pending) {
                    rescan(&u, a);
                    return;
                }
                if a.d.tracks != data {
                    a.shelf.reset_art();
                }
                a.d.install(data);
                a.files.prune(&a.d);
                hooks::notify(&u, &a.d, Some("library.changed"));
                if let Some(p) = a.pending.take()
                    && !accept(&mut a.d, &p)
                {
                    a.pending = Some(p);
                }
                let id = a.d.current().or(a.d.preview());
                if u.get_page() == 2 {
                    listen::read_sheet(&u, &mut a.d, id)
                } else {
                    a.d.lyric_id = None;
                    side_b::lyrics::invalidate();
                    u.set_matching(false);
                }
                if u.get_page() == 11 || (u.get_page() == 2 && a.shelf.listening_from == 11) {
                    a.shelf
                        .detail_ids
                        .retain(|id| a.d.tracks.get(*id).is_some_and(|t| !t.offline));
                    a.d.view = a.shelf.detail_ids.clone();
                }
                sync(&u, a);
            })
        });
    });
}
fn folder(u: &Studio, mode: String, for_track: Option<String>) {
    let w = u.as_weak();
    std::thread::spawn(move || {
        let dialog = rfd::FileDialog::new();
        let selected = match mode.as_str() {
            "lyric-dir" => dialog.set_title("选择歌词导出目录").pick_folder(),
            "attach" => dialog
                .set_title("选择本地歌词")
                .add_filter("歌词", &["lrc", "ttml", "yrc", "txt", "json"])
                .pick_file(),
            "import" => dialog
                .add_filter("歌单", &["m3u", "m3u8", "pls"])
                .pick_file(),
            "export" => dialog
                .add_filter("M3U8", &["m3u8"])
                .set_file_name("Side B.m3u8")
                .save_file(),
            _ => return,
        };
        let Some(file) = selected.and_then(|p| p.into_os_string().into_string().ok()) else {
            return;
        };
        let valid = mode != "attach" || side_b::lyrics::file(file.as_ref()).is_some();
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                match mode.as_str() {
                    "lyric-dir" => {
                        a.d.s.lyric_directory = file;
                        a.d.save();
                        watch(&u, a);
                        a.d.lyric_id = None;
                        rescan(&u, a);
                    }
                    "attach" => {
                        if valid && let Some(track) = for_track {
                            let current = a.d.current().or(a.d.preview());
                            let shown = current.is_some_and(|i| a.d.tracks[i].path == track);
                            a.d.s.lyric_files.insert(track, file);
                            a.d.save();
                            a.d.refresh_lyric_filter();
                            if shown {
                                listen::read_sheet(&u, &mut a.d, current);
                                u.set_show_words(true);
                            }
                        } else {
                            a.d.error = "无法读取歌词，请检查文件编码和时间标签".into()
                        }
                    }
                    "import" | "export" => {
                        let result = if mode == "import" {
                            a.d.import(file.as_ref())
                        } else {
                            a.d.export(file.as_ref())
                        };
                        a.d.error = match result {
                            Ok(()) => "歌单操作完成".into(),
                            Err(e) => e.to_string(),
                        };
                    }
                    _ => return,
                }
                sync(&u, a)
            })
        });
    });
}
fn load_lyric_cache(u: &Studio, a: &App) {
    if u.get_cache_loading() {
        return;
    }
    u.set_cache_loading(true);
    u.set_cache_path(
        side_b::lyrics::cache_directory()
            .to_string_lossy()
            .as_ref()
            .into(),
    );
    let rows =
        a.d.tracks
            .iter()
            .filter_map(side_b::lyrics::cache_metadata)
            .collect();
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let result = side_b::lyrics::cache_files(rows);
        let _ = weak.upgrade_in_event_loop(move |u| {
            u.set_cache_loading(false);
            match result {
                Ok(names) => {
                    u.set_cache_note("暂无缓存歌词".into());
                    u.set_cache_names(ModelRc::new(VecModel::from(
                        names
                            .into_iter()
                            .map(slint::SharedString::from)
                            .collect::<Vec<_>>(),
                    )));
                }
                Err(err) => {
                    u.set_cache_names(ModelRc::default());
                    u.set_cache_note(format!("无法读取歌词缓存 · {err}").into());
                }
            }
        });
    });
}
fn dispatch(u: &Studio, k: &str, n: i32) {
    if k == "minimize" {
        // Apply window properties immediately rather than waiting for a UI update.
        u.window().set_minimized(true);
        return;
    }
    if k == "settings-back" {
        // Restore the exact collection, search or album, including the selection.
        APP.with_borrow_mut(|a| {
            u.set_inspector("".into());
            u.set_page(a.settings_from);
            sync(u, a);
        });
        return;
    }
    if k == "restore" {
        let p = APP.with_borrow(|a| a.mini_from);
        dispatch(u, "page", p);
        return;
    }
    if k == "page" && n == 4 && u.get_page() != 4 {
        APP.with_borrow_mut(|a| {
            a.mini_from = u.get_page();
            u.set_mini_playback(a.mini_from == 2);
            a.return_zoomed = u.window().is_maximized();
            if !a.return_zoomed && !u.window().is_fullscreen() {
                a.previous = u.window().size().to_logical(u.window().scale_factor());
            }
        });
    }
    APP.with_borrow_mut(|a| {
        a.d.error.clear();
        if matches!(
            k,
            "step"
                | "nav"
                | "focus"
                | "play"
                | "album"
                | "collection"
                | "back"
                | "page"
                | "chunk"
                | "unmark"
                | "mark"
                | "range"
                | "mark-all"
        ) {
            a.shelf.keyboard_focus = k == "step";
        }
        if matches!(
            k,
            "nav" | "album" | "back" | "play" | "step" | "all" | "random"
        ) {
            a.files.clear_selection();
        }
        match k {
            "group-actions" | "track-actions" => commands::show(u, a, k == "track-actions", n),
            "save-now" | "save-tile" | "save-queue" | "save-slot" => {
                let ids = match k {
                    "save-now" => a.d.current().or(a.d.preview()).into_iter().collect(),
                    "save-tile" => a.shelf.source.get(n as usize).cloned().unwrap_or_default(),
                    "save-queue" => a.d.s.queue.clone(),
                    _ => a.d.s.queue.get(n as usize).copied().into_iter().collect(),
                };
                commands::choose(u, a, "save", ids);
                return;
            }
            "submit-list" => commands::submit(u, a),
            "panel" => {
                if !u.get_panel() {
                    u.set_cursor(-1);
                }
                u.set_panel(!u.get_panel())
            }
            "attach" | "reload" if !u.get_can_read() => {
                a.d.error = "请在设置 → 插件中安装歌词来源".into();
            }
            "attach" | "reload" => {
                let id = a.d.current().or(a.d.preview());
                if let Some(i) = id {
                    let path = a.d.tracks[i].path.clone();
                    if k == "attach" {
                        folder(u, k.into(), Some(path));
                        return;
                    }
                    a.d.s.lyric_files.remove(&path);
                    a.d.refresh_lyric_filter();
                    listen::read_sheet(u, &mut a.d, id);
                    a.d.save();
                    u.set_show_words(true);
                } else {
                    a.d.error = "先从资料库选择一首歌曲".into()
                }
            }
            "flow" => {
                a.d.s.flow = n.clamp(-2, 1) as i8;
                a.d.save();
            }
            "translation" | "crisp" | "zoom" | "motion" => {
                match k {
                    "translation" => a.d.s.hide_translation = !a.d.s.hide_translation,
                    "crisp" => a.d.s.clear_lyrics = !a.d.s.clear_lyrics,
                    "zoom" => {
                        a.d.s.lyric_zoom = if n == 0 {
                            0
                        } else {
                            (a.d.s.lyric_zoom + n).clamp(-4, 5)
                        }
                    }
                    _ => {
                        a.d.s.still = !u.get_still();
                        u.set_still(a.d.s.still);
                    }
                }
                a.d.save()
            }
            "listen" => {
                if u.get_page() == 2 {
                    u.set_page(a.shelf.listening_from);
                    u.window().set_fullscreen(false)
                } else {
                    a.shelf.listening_from = u.get_page();
                    u.set_page(2)
                }
            }
            "full" => u.window().set_fullscreen(!u.window().is_fullscreen()),
            "page" => {
                if n != 2 {
                    u.window().set_fullscreen(false)
                }
                if n == 15 {
                    extensions::manage(u, "browse".into(), String::new(), String::new(), None);
                }
                u.set_inspector("".into());
                if n == 8 {
                    preferences::devices(u);
                }
                let prev = u.get_page();
                if preferences::is_pane(n) && !preferences::is_pane(prev) && !matches!(prev, 2 | 4)
                {
                    a.settings_from = prev;
                }
                u.set_page(n);
                if n == 0 {
                    a.d.query.clear();
                    u.set_query("".into());
                    a.d.select(ALL);
                    a.shelf.chunk = 0;
                }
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
                    let w = u.as_weak();
                    u.window().set_maximized(false);
                    Timer::single_shot(Duration::from_millis(30), move || {
                        if let Some(u) = w.upgrade()
                            && u.get_page() == 4
                        {
                            u.window().set_size(slint::LogicalSize::new(540., 146.));
                        }
                    });
                } else if prev == 4 {
                    // Release the native mini-window limit before restoring the saved size.
                    use slint::winit_030::WinitWindowAccessor;
                    u.window().with_winit_window(|w| {
                        w.set_resizable(true);
                        w.set_max_inner_size(
                            None::<slint::winit_030::winit::dpi::LogicalSize<f64>>,
                        );
                    });
                    u.window().set_size(a.previous);
                    if a.return_zoomed {
                        // First restore the regular bounds, or unmaximizing
                        // later would return to the mini player's geometry.
                        let w = u.as_weak();
                        Timer::single_shot(Duration::from_millis(40), move || {
                            if let Some(u) = w.upgrade()
                                && u.get_page() != 4
                            {
                                u.window().set_maximized(true);
                            }
                        });
                    }
                }
            }
            "toggle-folders" | "toggle-lists" => {
                let flag = if k == "toggle-folders" {
                    &mut a.d.s.folders_collapsed
                } else {
                    &mut a.d.s.playlists_collapsed
                };
                *flag = !*flag;
                a.d.save();
            }
            "nav" if n == 9 => {
                library_ui::navigate(u, a, n);
                load_lyric_cache(u, a);
            }
            "refresh-lyric-cache" => load_lyric_cache(u, a),
            "open-lyric-cache" => {
                let file = u.get_cache_names().row_data(n as usize);
                if let Err(err) = side_b::lyrics::open_cache(file.as_deref()) {
                    a.d.error = format!("无法打开歌词缓存 · {err}");
                }
            }
            "folder" => source_ui::choose_folders(u),
            "lyric-dir" => folder(u, k.into(), None),
            _ if source_ui::action(u, a, k, n as usize) => {}
            "clear-lyrics-dir" => {
                a.d.s.lyric_directory.clear();
                a.d.save();
                watch(u, a);
                a.d.lyric_id = None;
                rescan(u, a);
            }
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
            "outputs" => {
                preferences::devices(u);
                return;
            }
            "eq" | "flat" | "eq-preset" | "eq-save" => {
                preferences::equalize(u, &mut a.d, k, n);
                return;
            }
            "set-mode" => {
                a.d.s.mode = n.clamp(0, 3) as usize;
                a.d.bag.clear();
                a.d.back.clear();
                a.d.save()
            }
            "step" => {
                if !a.d.view.is_empty() {
                    a.d.browse(n);
                    a.shelf.chunk = a.d.focus / 60
                }
            }
            _ => {
                let r = if k == "enter" {
                    a.d.play_view(a.d.focus)
                } else {
                    library_ui::click(u, a, k, n)
                };
                if let Err(e) = r {
                    a.d.error = e.to_string()
                }
            }
        }
        if matches!(k, "delay" | "speed") {
            a.d.save();
        }
        match k {
            "seek" | "volume" | "mute" | "delay" if a.d.error.is_empty() => {
                u.set_volume(a.d.s.volume);
                u.set_delay(format!("{} ms", a.d.s.lyric_offset).into());
                progress(u, &a.d);
                if k == "seek" {
                    hooks::notify(u, &a.d, Some("playback.seek"));
                }
                if k != "volume" && k != "mute" {
                    listen::reset(u)
                }
            }
            _ => sync(u, a),
        }
    })
}
#[cfg(windows)]
fn tray(u: &Studio) -> Option<tray_icon::TrayIcon> {
    use tray_icon::{menu::*, *};
    let menu = Menu::new();
    for (k, v) in [
        ("open", "打开 Side B"),
        ("toggle", "播放 / 暂停"),
        ("prev", "上一首"),
        ("next", "下一首"),
        ("quit", "退出"),
    ] {
        menu.append(&MenuItem::with_id(k, v, true, None)).ok()?;
    }
    let pixels = include_bytes!(concat!(env!("OUT_DIR"), "/tray.rgba"));
    let icon = tray_icon::Icon::from_rgba(pixels.to_vec(), 32, 32).ok()?;
    let tr = TrayIconBuilder::new()
        .with_tooltip("Side B")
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
#[cfg(windows)]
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
fn accept(d: &mut Deck, p: &Playback) -> bool {
    if p.track.is_empty() {
        return true;
    }
    let key = platform::key(&p.track);
    let Some(index) = d
        .tracks
        .iter()
        .position(|t| !t.offline && platform::key(&t.path) == key)
    else {
        return false;
    };
    if let Some(cursor) = d.s.queue.iter().position(|&n| n == index) {
        d.s.cursor = cursor;
    } else {
        d.s.queue = d.view.clone();
        d.s.cursor = d.s.queue.iter().position(|&n| n == index).unwrap_or(0);
    }
    d.focus = d.view.iter().position(|&n| n == index).unwrap_or(0);
    d.s.pos = p.seconds;
    if p.playing
        && let Err(e) = d.toggle()
    {
        d.error = e.to_string();
    }
    true
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(home())?;
    // Migrate a 0.5 folder-only profile once. Never start audio on launch.
    let incoming = (!home().join("library.sqlite").is_file()
        && home().join("player.json").is_file())
    .then(|| {
        let mut p = Playback::read(&home().join("player.json"));
        p.playing = false;
        p
    });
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
    let pending = essentials::prepare();
    i_slint_renderer_skia::liquid::enable();
    #[cfg(windows)]
    {
        // Slint supplies ICON_SMALL. Set ICON_BIG on every native window creation,
        // including when the player is restored from the notification area.
        use slint::winit_030::winit;
        use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
        slint::BackendSelector::new()
            .with_winit_window_attributes_hook(|attributes| {
                attributes.with_taskbar_icon(winit::window::Icon::from_resource(1, None).ok())
            })
            .select()?;
    }
    let u = Studio::new()?;
    #[cfg(windows)]
    u.set_ui_font("Microsoft YaHei UI".into());
    #[cfg(target_os = "macos")]
    u.set_ui_font("PingFang SC".into());
    // Native macOS already supplies the traffic lights and desktop gestures.
    u.set_custom_frame(!cfg!(target_os = "macos"));
    #[cfg(windows)]
    {
        use slint::winit_030::WinitWindowAccessor;
        let weak = u.as_weak();
        u.set_direct_drag(true);
        u.on_drag_window(move || {
            if let Some(u) = weak.upgrade()
                && !u.window().is_fullscreen()
            {
                u.window().with_winit_window(|w| {
                    let _ = w.drag_window();
                });
            }
        });
    }
    let (loader, requests) = std::sync::mpsc::channel::<side_b::audio::Open>();
    let w = u.as_weak();
    std::thread::spawn(move || {
        while let Ok(request) = requests.recv() {
            let request = requests.try_iter().last().unwrap_or(request);
            let ready = request.prepare();
            if w.upgrade_in_event_loop(move |u| {
                APP.with_borrow_mut(|a| {
                    a.d.accept_audio(ready);
                    sync(&u, a)
                })
            })
            .is_err()
            {
                break;
            }
        }
    });
    APP.with_borrow_mut(|a| a.d.loader = Some(loader));
    extensions::refresh_features(&u);
    extensions::bind(&u);
    essentials::start(&u, pending);
    updates::bind(&u);
    hooks::bind(&u);
    listen::bind(&u);
    let w = u.as_weak();
    u.on_queue_window(move || {
        if let Some(u) = w.upgrade() {
            if u.get_panel() {
                APP.with_borrow_mut(|a| library_ui::queue(&u, a, false));
            } else {
                let weak = u.as_weak();
                Timer::single_shot(Duration::from_millis(355), move || {
                    if let Some(u) = weak.upgrade().filter(|u| !u.get_panel()) {
                        u.set_upcoming(ModelRc::default());
                    }
                });
            }
        }
    });
    let w = u.as_weak();
    let art_settle = Timer::default();
    u.on_refract(move || {
        if let Some(u) = w.upgrade() {
            if u.get_page() == 12 {
                let weak = u.as_weak();
                art_settle.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(95),
                    move || {
                        if let Some(u) = weak.upgrade().filter(|u| u.get_page() == 12) {
                            APP.with(|state| {
                                if let Ok(mut app) = state.try_borrow_mut() {
                                    library_ui::resize_home(&u, &mut app);
                                }
                            });
                        }
                    },
                );
            }
            listen::request(&u)
        }
    });
    u.set_still(
        std::env::args().any(|x| x == "--snapshot")
            || std::env::var_os("SIDEB_REDUCE_MOTION").is_some()
            || APP.with_borrow(|a| a.d.s.still),
    );
    let motion =
        std::env::var_os("SIDEB_HOME").is_some() && std::env::args().any(|x| x == "--motion");
    #[cfg(feature = "view-tests")]
    let validating =
        std::env::var_os("SIDEB_HOME").is_some() && std::env::args().any(|x| x == "--view-test");
    #[cfg(not(feature = "view-tests"))]
    let validating = false;
    let selfcheck =
        std::env::var_os("SIDEB_HOME").is_some() && std::env::args().any(|x| x == "--selfcheck");
    let test = validating
        || motion
        || selfcheck
        || std::env::args().any(|x| matches!(x.as_str(), "--snapshot" | "--bench"));
    if selfcheck {
        let w = u.as_weak();
        Timer::single_shot(Duration::from_millis(1100), move || {
            let u = w.unwrap();
            assert!(u.get_albums().row_count() > 1);
            u.invoke_action("album".into(), 0);
            assert_eq!(u.get_page(), 11);
            assert!(u.get_songs().row_count() > 0);
            u.invoke_action("back".into(), 0);
            assert_eq!(u.get_page(), 12);
            u.invoke_action("nav".into(), 1);
            assert_eq!(u.get_page(), 10);
            u.invoke_action("nav".into(), 3);
            let (track_count, ncm_count) = APP.with_borrow(|a| {
                let tracks = a.d.tracks.iter().filter(|t| !t.offline);
                (
                    tracks.clone().count(),
                    tracks
                        .filter(|t| t.path.to_ascii_lowercase().ends_with(".ncm"))
                        .count(),
                )
            });
            assert!(track_count > 1 && ncm_count > 0);
            assert_eq!(u.get_songs().row_count(), track_count);
            if APP.with_borrow(|a| a.d.s.lists.contains_key("Empty")) {
                u.invoke_named("list".into(), "Empty".into());
            } else {
                u.invoke_named("create".into(), "Empty".into());
            }
            assert_eq!(u.get_songs().row_count(), 0);
            u.invoke_action("nav".into(), 3);
            u.invoke_action("step".into(), 1);
            u.invoke_named("save".into(), "Test list".into());
            u.invoke_named("list".into(), "Test list".into());
            assert_eq!(u.get_songs().row_count(), 1);
            u.invoke_named("list".into(), ALL.into());
            u.invoke_named("search".into(), "ext:ncm".into());
            assert_eq!(u.get_count().as_str(), format!("001  /  {ncm_count:03}"));
            u.invoke_named("search".into(), "".into());
            u.invoke_action("eq".into(), 502);
            u.invoke_action("flat".into(), 0);
            for i in [1, 2, 3, 4, 5, 6, 7, 8, 0] {
                u.invoke_action("page".into(), i);
                assert_eq!(u.get_page(), i)
            }
            APP.with_borrow_mut(|a| a.d.volume(0.));
            u.invoke_action("enter".into(), 0);
            u.invoke_action("panel".into(), 0);
            assert_eq!(u.get_queue_count() as usize, track_count);
            assert!(u.get_upcoming().row_count() > 0);
            u.invoke_action("queued".into(), 0);
            u.invoke_action("panel".into(), 0);
            let before = APP.with_borrow(|a| a.d.current());
            assert!(before.is_some());
            u.invoke_action("nav".into(), 2);
            u.invoke_action("album".into(), 0);
            assert_eq!(APP.with_borrow(|a| a.d.current()), before);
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
    #[cfg(windows)]
    let _hot = if test { None } else { shortcuts(&u) };
    #[cfg(windows)]
    let tr = if test { None } else { tray(&u) };
    #[cfg(not(windows))]
    let tr: Option<()> = None;
    if tr.is_some() {
        let w = u.as_weak();
        u.window().on_close_requested(move || {
            if let Some(u) = w.upgrade() {
                let _ = u.hide();
            }
            slint::CloseRequestResponse::KeepWindowShown
        });
    } else {
        u.window().on_close_requested(|| {
            let _ = slint::quit_event_loop();
            slint::CloseRequestResponse::HideWindow
        });
    }
    let w = u.as_weak();
    u.on_action(move |k, n| dispatch(&w.unwrap(), &k, n));
    let w = u.as_weak();
    u.on_named(move |k, name| {
        APP.with_borrow_mut(|a| {
            let u = w.unwrap();
            a.d.error.clear();
            if matches!(k.as_str(), "list" | "search" | "create" | "import") {
                a.files.clear_selection();
            }
            a.shelf.keyboard_focus = false;
            match k.as_str() {
                "editor" => {
                    commands::editor(&u, a, &name);
                    return;
                }
                "detach" => source_ui::detach(&u, a, &name),
                "device" => {
                    a.d.s.device = name.into();
                    u.set_output_missing(false);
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
                                if !a.d.query.is_empty() {
                                    u.set_page(1);
                                    a.d.select(ALL)
                                }
                                sync(&u, a)
                            })
                        });
                    });
                }
                "create" => {
                    let name = name.trim();
                    if name.is_empty()
                        || LISTS.contains(&name)
                        || a.d.s.lists.contains_key(name)
                        || a.d.s.rules.contains_key(name)
                    {
                        a.d.error = "请输入未使用的播放列表名称".into()
                    } else {
                        a.d.s.playlists_collapsed = false;
                        a.d.s.lists.insert(name.into(), vec![]);
                        a.d.save();
                        u.set_page(1);
                        u.set_target(name.into());
                        a.d.query.clear();
                        u.set_query("".into());
                        a.d.select(name);
                    }
                }
                "search" => {
                    a.shelf.chunk = 0;
                    u.set_page(if name.is_empty() { 13 } else { 1 });
                    a.d.select(ALL);
                    a.d.query = name.into();
                    a.d.focus = 0;
                    a.d.refresh()
                }
                "list" => {
                    if u.get_page() == 2 {
                        u.window().set_fullscreen(false);
                    }
                    u.set_page(1);
                    a.shelf.chunk = 0;
                    a.d.query.clear();
                    u.set_query("".into());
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
                        a.d.error = "请先输入播放列表名称".into()
                    } else {
                        a.d.edit(&name, false)
                    }
                }
                "import" | "export" => folder(&u, k.into(), None),
                _ => {
                    if let Err(e) = a.d.arrange(&k, &name) {
                        a.d.error = e.to_string()
                    }
                }
            }
            sync(&u, a)
        })
    });
    APP.with_borrow_mut(|a| {
        if let Some(p) = incoming {
            if !p.root.is_empty()
                && !a
                    .d
                    .s
                    .roots
                    .iter()
                    .any(|r| platform::key(r) == platform::key(&p.root))
            {
                a.d.add_collections(vec![p.root.clone()]);
            }
            a.d.volume(p.volume);
            if !accept(&mut a.d, &p) {
                a.pending = Some(p);
            }
        }
        if std::env::args_os().any(|arg| arg == "--resume-after-update")
            && a.d.current().is_some()
            && !a.d.playing()
            && let Err(e) = a.d.toggle()
        {
            a.d.error = e.to_string();
        }
        sync(&u, a);
        if (a.pending.is_some() || a.d.tracks.is_empty()) && !a.d.s.roots.is_empty() {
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
                if before != a.d.current() || !a.d.playing() {
                    sync(&w.unwrap(), a)
                } else if let Some(u) = w.upgrade()
                    && u.window().is_visible()
                    && !u.window().is_minimized()
                {
                    // Keep a single clock for the playhead. The animated view
                    // interpolates the device position on presentation.
                    if u.get_page() == 2 {
                        listen::request(&u);
                    } else {
                        progress(&u, &a.d);
                    }
                }
            }
        })
    });
    source_ui::connect(&u);
    u.set_fps_limit(cadence::MAX_FPS as i32);
    let mini = u.as_weak();
    u.on_mini_clock(move || {
        if let Some(u) = mini.upgrade()
            && u.get_page() == 4
            && u.window().is_visible()
        {
            APP.with_borrow(|a| listen::mini_clock(&u, &a.d));
        }
    });
    listen::connect(&u, validating);
    u.show()?;
    #[cfg(windows)]
    resize_win::attach(u.window());

    #[cfg(windows)]
    APP.with_borrow(|a| {
        a.reclaim.start(
            TimerMode::SingleShot,
            Duration::from_secs(4),
            reclaim_unused_heap,
        )
    });
    u.set_flat_bar(!i_slint_renderer_skia::liquid::available());
    #[cfg(feature = "view-tests")]
    if validating {
        validation::start(&u);
    }
    if motion {
        let w = u.as_weak();
        for frame in 0..146 {
            let w = w.clone();
            Timer::single_shot(Duration::from_millis(1700 + frame * 40), move || {
                let u = w.unwrap();
                match frame {
                    0 => APP.with_borrow_mut(|a| {
                        a.d.s.queue = a.d.view.clone();
                        a.d.s.cursor = 0;
                        sync(&u, a);
                    }),
                    21 | 44 => dispatch(&u, "panel", 0),
                    56 => dispatch(&u, "nav", 8),
                    77 => dispatch(&u, "nav", 2),
                    96 => dispatch(&u, "album", 0),
                    117 => dispatch(&u, "listen", 0),
                    145 => {
                        let _ = slint::quit_event_loop();
                        return;
                    }
                    _ => {}
                }
                let img = u.window().take_snapshot().unwrap();
                std::fs::write(format!("out/motion/{frame:03}.rgba"), img.as_bytes()).unwrap();
            });
        }
    }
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
        Timer::single_shot(Duration::from_millis(3000), move || {
            let u = w.unwrap();
            for i in [
                15, 16, 17, 0, 1, 2, 3, 5, 6, 7, 8, 18, 19, 20, 9, 10, 11, 12, 13, 14,
            ] {
                if i == 15 {
                    dispatch(&u, "page", 12);
                } else if (18..=20).contains(&i) {
                    dispatch(&u, "page", [16, 14, 15][(i - 18) as usize]);
                } else if i == 16 {
                    dispatch(&u, "panel", 0);
                } else if i == 17 {
                    u.set_panel(false);
                    dispatch(&u, "nav", 8);
                } else if i == 11 {
                    dispatch(&u, "page", 9);
                    dispatch(&u, "album", 0);
                } else if i == 13 {
                    u.set_drawer(false);
                    dispatch(&u, "page", 0);
                    u.set_create(true)
                } else if i == 14 {
                    u.set_create(false);
                    dispatch(&u, "page", 4);
                } else if i == 12 {
                    dispatch(&u, "track-actions", 0)
                } else {
                    dispatch(&u, "page", i);
                }
                if u.get_page() == 2 {
                    APP.with_borrow(|a| listen::frame(&u, &a.d));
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
            Timer::single_shot(Duration::from_millis(340), move || {
                let img = u.window().take_snapshot().unwrap();
                image::save_buffer(
                    "out/scene14.png",
                    img.as_bytes(),
                    img.width(),
                    img.height(),
                    image::ColorType::Rgba8,
                )
                .unwrap();
                let _ = slint::quit_event_loop();
            });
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
