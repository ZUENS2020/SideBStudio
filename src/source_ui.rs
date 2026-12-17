//! Folder collections, selection and background copies, independent of playlists.
use super::*;
use side_b::collections;
use side_b::plugins::Kind;
use std::{
    collections::{HashSet, VecDeque},
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Default)]
pub struct Files {
    pub marked: HashSet<usize>,
    anchor: Option<usize>,
    choosing: Vec<PathBuf>,
    pub copying: Option<String>,
    pending: VecDeque<(String, Vec<PathBuf>)>,
    pub status: String,
}

impl Files {
    pub fn clear_selection(&mut self) {
        self.marked.clear();
        self.anchor = None;
    }
    pub fn prune(&mut self, d: &Deck) {
        if self.marked.is_empty() {
            return;
        }
        let visible: HashSet<_> = d.view.iter().copied().collect();
        self.marked.retain(|id| visible.contains(id));
        self.anchor = self.anchor.filter(|id| visible.contains(id));
    }
    fn paths(&self, d: &Deck, drag: Option<usize>) -> Vec<PathBuf> {
        let selected = |id: &usize| match drag {
            Some(source) if !self.marked.contains(&source) => *id == source,
            _ => self.marked.contains(id),
        };
        d.view
            .iter()
            .filter(|id| selected(id))
            .filter_map(|id| d.tracks.get(*id))
            .filter(|t| !t.offline && !t.path.is_empty())
            .map(|t| PathBuf::from(&t.path))
            .collect()
    }
}

pub fn update(u: &Studio, a: &App) {
    let d = &a.d;
    u.set_collection(d.collection.map_or(-1, |i| i as i32));
    u.set_marks(a.files.marked.len() as i32);
    let mut names = std::collections::HashMap::new();
    for p in &d.s.roots {
        *names.entry(collections::name(p)).or_insert(0) += 1;
    }
    let choices =
        d.s.roots
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let name = collections::name(path);
                let label = if names[name] > 1 {
                    let folder = Path::new(path)
                        .parent()
                        .and_then(|p| p.to_str())
                        .unwrap_or("");
                    format!("{name} · {}", collections::name(folder))
                } else {
                    name.to_string()
                };
                MusicFolder {
                    name: name.into(),
                    label: label.into(),
                    path: path.as_str().into(),
                    count: d.collections.get(i).map_or(0, Vec::len) as i32,
                }
            })
            .collect();
    u.set_sources(library_ui::reconcile(u.get_sources(), choices));
}

fn open(u: &Studio, a: &mut App, i: usize) {
    if i >= a.d.s.roots.len() {
        return;
    }
    a.files.clear_selection();
    a.shelf.chunk = 0;
    u.set_query("".into());
    u.set_target("".into());
    u.set_page(1);
    a.d.select_collection(i);
    u.window().set_fullscreen(false);
}

pub fn add(u: &Studio, a: &mut App, paths: Vec<String>) {
    let first = a.d.s.roots.len();
    let previous = paths.first().and_then(|p| {
        let path = platform::key(p);
        a.d.s
            .roots
            .iter()
            .position(|r| Path::new(&path) == Path::new(&platform::key(r)))
    });
    let added = a.d.add_collections(paths);
    if added > 0 {
        watch(u, a);
        if u.get_page() != 2 && u.get_page() != 4 {
            if added == 1 {
                open(u, a, first)
            } else {
                library_ui::navigate(u, a, 3)
            }
        }
    } else if let Some(i) = previous {
        if u.get_page() != 2 && u.get_page() != 4 {
            open(u, a, i)
        }
        a.d.error = "这个文件夹已在资料库中".into();
    }
    rescan(u, a);
}

pub fn choose_folders(u: &Studio) {
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let Some(paths) = rfd::FileDialog::new()
            .set_title("添加音乐文件夹（可多选）")
            .pick_folders()
        else {
            return;
        };
        let paths = paths
            .into_iter()
            .filter(|p| p.is_dir())
            .filter_map(|p| p.into_os_string().into_string().ok())
            .collect::<Vec<_>>();
        if !paths.is_empty() {
            let _ = weak.upgrade_in_event_loop(move |u| {
                APP.with_borrow_mut(|a| {
                    add(&u, a, paths);
                    sync(&u, a);
                })
            });
        }
    });
}

pub fn detach(u: &Studio, a: &mut App, path: &str) {
    if a.files.copying.as_deref() == Some(path) || a.files.pending.iter().any(|(r, _)| r == path) {
        a.d.error = "歌曲正在复制到这个集合，请稍后再移除".into();
        return;
    }
    if a.d.detach_collection(path) {
        a.files.clear_selection();
        a.pending = None;
        library_ui::navigate(u, a, 3);
        a.shelf.detail_ids.clear();
        watch(u, a);
        if a.scanning {
            a.rescan_pending = true;
        }
        hooks::notify(u, &a.d, Some("library.changed"));
        if a.d.error.is_empty() {
            a.d.error = format!("已移除「{}」，磁盘文件已保留", collections::name(path));
        }
    }
}

fn choose_songs(u: &Studio, root: String) {
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let plugins = plugins::current();
        let mut ext = media::STANDARD.to_vec();
        ext.extend(
            plugins
                .iter()
                .filter(|p| p.active() && p.info.kind == Kind::Decoder)
                .flat_map(|p| p.info.extensions.iter().map(String::as_str)),
        );
        ext.sort_unstable();
        ext.dedup();
        if let Some(files) = rfd::FileDialog::new()
            .set_title("复制歌曲到音乐文件夹（可多选）")
            .add_filter("音频文件", &ext)
            .pick_files()
        {
            receive(&weak, Some(root), files);
        }
    });
}

pub fn receive(weak: &slint::Weak<Studio>, target: Option<String>, files: Vec<PathBuf>) {
    let _ = weak.upgrade_in_event_loop(move |u| {
        APP.with_borrow_mut(|a| {
            if let Some(root) = target {
                enqueue(&u, a, root, files)
            } else {
                choose_target(&u, a, files)
            }
            sync(&u, a);
        })
    });
}

fn choose_target(u: &Studio, a: &mut App, files: Vec<PathBuf>) {
    if files.is_empty() {
        return;
    }
    if a.d.s.roots.is_empty() {
        a.d.error = "请先添加一个音乐文件夹".into();
    } else {
        u.set_copy_count(files.len() as i32);
        a.files.choosing = files;
        u.set_source_dialog(2);
    }
}

fn enqueue(u: &Studio, a: &mut App, root: String, files: Vec<PathBuf>) {
    if !a.d.s.roots.contains(&root) {
        a.d.error = "该集合已移除，未复制歌曲".into();
        return;
    }
    if files.is_empty() {
        return;
    }
    a.files.clear_selection();
    a.files.pending.push_back((root, files));
    if a.files.copying.is_none() {
        next_batch(u, a);
    }
}

fn next_batch(u: &Studio, a: &mut App) {
    let Some((root, files)) = a.files.pending.pop_front() else {
        return;
    };
    let total = files.len();
    let label = collections::name(&root).to_owned();
    let message = move |done: usize| format!("正在复制到「{label}」 · {done} / {total}");
    a.files.status = message(0);
    a.files.copying = Some(root.clone());
    let weak = u.as_weak();
    std::thread::spawn(move || {
        let mut last = Instant::now();
        let report = collections::copy_into(Path::new(&root), &files, |done| {
            if last.elapsed() >= Duration::from_millis(150) {
                last = Instant::now();
                let status = message(done);
                let _ = weak.upgrade_in_event_loop(move |u| {
                    APP.with_borrow_mut(|a| {
                        u.set_status(status.as_str().into());
                        a.files.status = status;
                    })
                });
            }
        });
        let _ = weak.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                a.files.copying = None;
                a.files.status.clear();
                a.d.error = report.message(&root);
                if !a.files.pending.is_empty() {
                    next_batch(&u, a);
                } else {
                    rescan(&u, a);
                }
                sync(&u, a);
            })
        });
    });
}

pub fn action(u: &Studio, a: &mut App, k: &str, i: usize) -> bool {
    match k {
        "collection" => open(u, a, i),
        "pick-songs" => {
            if let Some(root) = a.d.s.roots.get(i) {
                choose_songs(u, root.clone())
            }
        }
        "mark" | "range" => {
            if let Some(&id) = a.d.view.get(i) {
                if k == "range" {
                    let start = a
                        .files
                        .anchor
                        .and_then(|id| a.d.view.iter().position(|&v| v == id))
                        .unwrap_or(a.d.focus.min(a.d.view.len() - 1));
                    a.files.anchor = Some(a.d.view[start]);
                    a.files.marked = a.d.view[start.min(i)..=start.max(i)]
                        .iter()
                        .copied()
                        .collect();
                } else {
                    a.files.anchor = Some(id);
                    if !a.files.marked.insert(id) {
                        a.files.marked.remove(&id);
                    }
                }
                a.d.focus = i;
            }
        }
        "pick" => {
            if let Some(i) = a.d.preview() {
                a.files.anchor = Some(i);
                a.files.marked.insert(i);
            }
        }
        "copy-song" => {
            if let Some(i) = a.d.preview() {
                choose_target(u, a, vec![PathBuf::from(&a.d.tracks[i].path)]);
            }
        }
        "mark-all" => a.files.marked = a.d.view.iter().copied().collect(),
        "unmark" => a.files.clear_selection(),
        "copy-selection" => choose_target(u, a, a.files.paths(&a.d, None)),
        "destination" => {
            let files = std::mem::take(&mut a.files.choosing);
            u.set_source_dialog(0);
            if let Some(root) = a.d.s.roots.get(i).cloned() {
                enqueue(u, a, root, files);
            }
        }
        "cancel-source" => {
            a.files.choosing.clear();
            u.set_source_dialog(0);
        }
        _ => return false,
    }
    true
}

// In-app drag payloads contain only a stable local track ID. Paths supplied by
// other applications are processed separately by the native file drop handler.
pub fn connect(u: &Studio) {
    let weak = u.as_weak();
    u.on_drop_track(move |target, id| {
        let Some(u) = weak.upgrade() else { return };
        let Some(folder) = u.get_sources().row_data(target as usize) else {
            return;
        };
        let files = APP.with_borrow(|a| a.files.paths(&a.d, Some(id as usize)));
        receive(&weak, Some(folder.path.into()), files);
    });
}
