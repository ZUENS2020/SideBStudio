//! Library tasks shared by the main view, source picker and extension manager.
use super::{APP, App, Studio, dispatch, hooks, listen, sync};
use side_b::{
    deck::{Deck, home, scan},
    media,
    platform::{self, Playback},
    plugins,
};
use slint::{ComponentHandle, ModelRc, TimerMode, VecModel};
use std::time::Duration;

fn matches_plugin_suffix(path: &std::path::Path) -> bool {
    // Some plugins use multi-part suffixes such as .t.lrc.
    let path = path.to_string_lossy().to_lowercase();
    plugins::current()
        .iter()
        .filter(|plugin| plugin.active())
        .any(|plugin| {
            plugin.info.suffixes.iter().any(|suffix| {
                path.strip_suffix(suffix.as_str())
                    .is_some_and(|stem| stem.ends_with('.'))
            })
        })
}

fn schedule_scan(u: Studio) {
    let weak = u.as_weak();
    let scan = move || {
        if let Some(u) = weak.upgrade() {
            APP.with_borrow_mut(|a| rescan(&u, a));
        }
    };
    APP.with_borrow(|a| {
        a.scan_delay
            .start(TimerMode::SingleShot, Duration::from_millis(900), scan)
    });
}

pub(super) fn watch(u: &Studio, a: &mut App) {
    use notify::{RecursiveMode, Watcher};
    let weak = u.as_weak();
    a.scan_delay.stop();
    let changed = move |event: notify::Result<notify::Event>| {
        let Ok(event) = event else { return };
        if event.kind.is_access() {
            return;
        }
        let activate = event
            .paths
            .iter()
            .any(|p| p.file_name().is_some_and(|n| n == "activate"));
        if activate {
            let _ = weak.upgrade_in_event_loop(|u| dispatch(&u, "open", 0));
        } else if event
            .paths
            .iter()
            .any(|p| media::supported(p) || p.is_dir() || matches_plugin_suffix(p))
        {
            // Restart one timer for the whole burst, including bulk copies.
            let _ = weak.upgrade_in_event_loop(schedule_scan);
        }
    };
    if let Ok(mut watcher) = notify::recommended_watcher(changed) {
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

pub(super) fn rescan(u: &Studio, a: &mut App) {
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
    let old = a.d.tracks.to_vec();
    std::thread::spawn(move || {
        let data = scan(roots, old);
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| finish_scan(&u, a, data));
        });
    });
}

fn finish_scan(u: &Studio, a: &mut App, data: Vec<media::Track>) {
    a.scanning = false;
    if std::mem::take(&mut a.rescan_pending) {
        rescan(u, a);
        return;
    }
    if a.d.tracks.local != data {
        a.shelf.reset_art(u);
    }
    a.d.install(data);
    a.files.prune(&a.d);
    hooks::notify(u, &a.d, Some("library.changed"));
    if let Some(p) = a.pending.take()
        && !accept(&mut a.d, &p)
    {
        a.pending = Some(p);
    }
    let id = a.d.current_or_preview();
    if u.get_page() == 2 {
        listen::read_sheet(u, &mut a.d, id)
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
    sync(u, a);
}

/// The target track travels with the dialog, even if the user skips ahead.
pub(super) enum FileRequest {
    LyricDirectory,
    AttachLyrics(String),
    ImportPlaylist,
    ExportPlaylist,
}

impl FileRequest {
    pub(super) fn open(self, u: &Studio) {
        let weak = u.as_weak();
        std::thread::spawn(move || {
            let Some(file) = self.pick() else { return };
            let valid = !matches!(self, Self::AttachLyrics(_))
                || side_b::lyrics::file(file.as_ref()).is_some();
            let _ = weak.upgrade_in_event_loop(move |u| {
                APP.with_borrow_mut(|a| {
                    if valid {
                        self.apply(&u, a, file);
                    } else {
                        a.d.error = "无法读取歌词，请检查文件编码和时间标签".into();
                    }
                    sync(&u, a);
                });
            });
        });
    }

    fn pick(&self) -> Option<String> {
        let dialog = rfd::FileDialog::new();
        let file = match self {
            Self::LyricDirectory => dialog.set_title("选择歌词导出目录").pick_folder(),
            Self::AttachLyrics(_) => dialog
                .set_title("选择本地歌词")
                .add_filter("歌词", &["lrc", "ttml", "yrc", "txt", "json"])
                .pick_file(),
            Self::ImportPlaylist => dialog
                .add_filter("歌单", &["m3u", "m3u8", "pls"])
                .pick_file(),
            Self::ExportPlaylist => dialog
                .add_filter("M3U8", &["m3u8"])
                .set_file_name("Side B.m3u8")
                .save_file(),
        }?;
        file.into_os_string().into_string().ok()
    }

    fn apply(self, u: &Studio, a: &mut App, file: String) {
        let result = match self {
            Self::LyricDirectory => {
                a.d.s.lyric_directory = file;
                a.d.save();
                watch(u, a);
                a.d.lyric_id = None;
                rescan(u, a);
                return;
            }
            Self::AttachLyrics(track) => {
                let current = a.d.current_or_preview();
                let shown = current.is_some_and(|i| a.d.tracks[i].path == track);
                a.d.s.lyric_files.insert(track, file);
                a.d.save();
                a.d.refresh_lyric_filter();
                if shown {
                    listen::read_sheet(u, &mut a.d, current);
                    u.set_show_words(true);
                }
                return;
            }
            Self::ImportPlaylist => a.d.import(file.as_ref()),
            Self::ExportPlaylist => a.d.export(file.as_ref()),
        };
        a.d.error = match result {
            Ok(()) => "歌单操作完成".into(),
            Err(e) => e.to_string(),
        };
    }
}

pub(super) fn manage_cache(
    u: &Studio,
    a: &App,
    row: super::CachedLyric,
    action: side_b::lyrics::CacheAction,
) {
    if u.get_cache_loading() {
        return;
    }
    u.set_deleting_cache("".into());
    u.set_cache_loading(true);
    let name = row.name.to_string();
    let track = a.d.tracks.get(row.index as usize).cloned();
    if row.index >= 0 && track.is_none() {
        u.set_cache_loading(false);
        load_lyric_cache(u, a);
        return;
    }
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let result = side_b::lyrics::manage_cache(&name, track.as_ref(), action);
        let _ = weak.upgrade_in_event_loop(move |u| {
            u.set_cache_loading(false);
            APP.with_borrow_mut(|a| {
                if let Err(err) = result {
                    a.d.error = err;
                    sync(&u, a);
                } else {
                    load_lyric_cache(&u, a);
                }
            });
        });
    });
}

pub(super) fn load_lyric_cache(u: &Studio, a: &App) {
    if u.get_cache_loading() {
        return;
    }
    u.set_cache_loading(true);
    u.set_deleting_cache("".into());
    u.set_cache_picker(-1);
    u.set_cache_path(
        side_b::lyrics::cache_directory()
            .to_string_lossy()
            .as_ref()
            .into(),
    );
    let rows =
        a.d.tracks
            .iter()
            .enumerate()
            .filter_map(|(i, t)| Some((i, side_b::lyrics::cache_metadata(t)?)))
            .collect();
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let result = side_b::lyrics::cache_files(rows);
        let _ = weak.upgrade_in_event_loop(move |u| {
            u.set_cache_loading(false);
            match result {
                Ok(page) => {
                    u.set_cache_sources(ModelRc::new(VecModel::from(
                        page.sources
                            .into_iter()
                            .map(|s| super::CacheOption {
                                label: s.label.into(),
                                key: s.key.into(),
                            })
                            .collect::<Vec<_>>(),
                    )));
                    let names = page.rows;
                    u.set_cache_note("暂无缓存歌词".into());
                    u.set_cache_names(ModelRc::new(VecModel::from(
                        names
                            .into_iter()
                            .map(|entry| super::CachedLyric {
                                name: entry.name.into(),
                                index: entry.index.map_or(-1, |i| i as i32),
                                retry: entry.retry,
                                origin: entry.origin.into(),
                            })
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

pub(super) fn accept(d: &mut Deck, p: &Playback) -> bool {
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
        d.window.clear();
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
