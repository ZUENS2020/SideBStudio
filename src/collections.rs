//! A collection is an index over one library root. Track IDs are stable even
//! when a source is detached, so bringing it back restores likes and playlists.
use crate::{
    deck::{ALL, Deck},
    media,
    platform::key,
};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

pub fn name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
}

pub fn unique(roots: &mut Vec<String>) {
    let mut seen = HashSet::new();
    roots.retain(|r| !r.is_empty() && seen.insert(PathBuf::from(key(r))));
}

impl Deck {
    /// Rebuild only when library membership changes, never per frame or per song.
    pub(crate) fn index_collections(&mut self) {
        self.collections = vec![Vec::new(); self.s.roots.len()];
        if self.collections.is_empty() {
            return;
        }
        let lookup: HashMap<_, _> = self
            .s
            .roots
            .iter()
            .enumerate()
            .map(|(i, r)| (PathBuf::from(key(r)), i))
            .collect();
        for (id, track) in self.tracks.iter().enumerate().filter(|(_, t)| !t.offline) {
            let file = key(&track.path);
            for ancestor in Path::new(&file).ancestors().skip(1) {
                if let Some(i) = lookup.get(ancestor) {
                    self.collections[*i].push(id);
                }
            }
        }
    }

    pub fn select_collection(&mut self, i: usize) {
        if i < self.collections.len() {
            self.kind = ALL.into();
            self.collection = Some(i);
            self.query.clear();
            self.focus = 0;
            self.refresh();
        }
    }

    /// Dialogs return a batch. Keep the existing order and the first spelling of each path.
    pub fn add_collections(&mut self, paths: Vec<String>) -> usize {
        let before = self.s.roots.len();
        self.s.roots.extend(paths);
        unique(&mut self.s.roots);
        let added = self.s.roots.len().saturating_sub(before);
        if added > 0 {
            self.s.folders_collapsed = false;
            self.index_collections();
            self.save();
        }
        added
    }

    /// Pure library operation. Never open, move, or delete any source files.
    pub fn detach_collection(&mut self, root: &str) -> bool {
        let Some(i) = self.s.roots.iter().position(|p| p == root) else {
            return false;
        };
        self.s.roots.remove(i);
        let removed = self.collections.remove(i);
        let mut kept = vec![false; self.tracks.len()];
        for &id in self.collections.iter().flatten() {
            kept[id] = true;
        }
        for id in removed {
            if !kept[id] {
                self.tracks[id].offline = true;
            }
        }
        if let Some(active) = self.collection {
            if i == active {
                self.collection = None;
                self.focus = 0;
                self.query.clear();
            } else if i < active {
                self.collection = Some(active - 1);
            }
        }
        self.repair_queue();
        self.refresh();
        if let Err(e) = self.write("tracks", &self.tracks.local) {
            self.error = e.to_string();
        }
        self.save();
        true
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct CopyReport {
    pub copied: usize,
    pub skipped: usize,
    pub renamed: usize,
    pub failed: usize,
    pub error: String,
}

impl CopyReport {
    pub fn message(&self, root: &str) -> String {
        let mut msg = format!("已复制 {} 首到「{}」", self.copied, name(root));
        if self.renamed != 0 {
            msg.push_str(&format!("，同名另存 {} 首", self.renamed));
        }
        if self.skipped != 0 {
            msg.push_str(&format!("，已存在 {} 首", self.skipped));
        }
        if self.failed != 0 {
            msg.push_str(&format!("，失败 {} 项 · {}", self.failed, self.error));
        }
        msg
    }
}

fn same_bytes(source: &Path, candidate: &Path) -> io::Result<bool> {
    let mut left = File::open(source)?;
    let mut right = File::open(candidate)?;
    if left.metadata()?.len() != right.metadata()?.len() {
        return Ok(false);
    }
    let mut a = [0; 32 * 1024];
    let mut b = [0; 32 * 1024];
    loop {
        let n = left.read(&mut a)?;
        if n == 0 {
            return Ok(right.read(&mut b)? == 0);
        }
        right.read_exact(&mut b[..n])?;
        if a[..n] != b[..n] {
            return Ok(false);
        }
    }
}

enum Copy {
    Exists,
    Original,
    Numbered,
}

fn copy_one(root: &Path, path: &Path) -> io::Result<Copy> {
    if !media::supported(path) || !path.is_file() {
        return Err(io::Error::other("请选择受支持的音频文件"));
    }
    let source = path.canonicalize()?;
    if source.starts_with(root) {
        return Ok(Copy::Exists);
    }
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| io::Error::other("文件名不可用"))?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .ok_or_else(|| io::Error::other("缺少扩展名"))?;
    // Write into an unindexed temporary file. Publish a complete track with
    // no-clobber semantics, including when another writer wins a filename race.
    let mut pending = None;
    for n in 1..=10000 {
        let candidate = if n == 1 {
            root.join(path.file_name().unwrap())
        } else {
            root.join(format!("{stem} ({n}).{ext}"))
        };
        match fs::symlink_metadata(&candidate) {
            Ok(meta) => {
                if meta.is_file() && same_bytes(&source, &candidate)? {
                    return Ok(Copy::Exists);
                }
                continue;
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        let temp = if let Some(ready) = pending.take() {
            ready
        } else {
            let mut temp = tempfile::Builder::new()
                .prefix(".sideb-")
                .suffix(".part")
                .tempfile_in(root)?;
            let mut input = File::open(&source)?;
            let expected = input.metadata()?.len();
            if io::copy(&mut input, temp.as_file_mut())? != expected {
                return Err(io::Error::other("复制时源文件发生变化"));
            }
            temp.as_file().sync_all()?;
            temp
        };
        match temp.persist_noclobber(&candidate) {
            Ok(_) => {
                return Ok(if n == 1 {
                    Copy::Original
                } else {
                    Copy::Numbered
                });
            }
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
                pending = Some(e.file);
                if fs::symlink_metadata(&candidate)?.is_file() && same_bytes(&source, &candidate)? {
                    return Ok(Copy::Exists);
                }
            }
            Err(e) => return Err(e.error),
        }
    }
    Err(io::Error::other("同名文件过多"))
}

/// Both the file picker and drag-and-drop use the same copy-only path.
/// Only files explicitly selected by the user may leave their source directory.
pub fn copy_into(root: &Path, paths: &[PathBuf], mut progress: impl FnMut(usize)) -> CopyReport {
    let mut report = CopyReport::default();
    let Some(destination) = root.canonicalize().ok().filter(|p| p.is_dir()) else {
        return CopyReport {
            failed: paths.len(),
            error: "目标文件夹不可用".into(),
            ..Default::default()
        };
    };
    for (i, path) in paths.iter().enumerate() {
        match copy_one(&destination, path) {
            Ok(Copy::Exists) => report.skipped += 1,
            Ok(copied) => {
                report.copied += 1;
                if matches!(copied, Copy::Numbered) {
                    report.renamed += 1;
                }
            }
            Err(e) => {
                report.failed += 1;
                if report.failed == 1 {
                    report.error = format!(
                        "{} · {e}",
                        path.file_name().unwrap_or_default().to_string_lossy()
                    );
                }
            }
        }
        progress(i + 1);
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deck::{FAV, scan};
    use rusqlite::Connection;
    fn path(root: &Path) -> String {
        root.to_str().unwrap().to_owned()
    }

    #[test]
    fn overlapping_sources_are_a_union_and_detach_never_changes_media() {
        let tmp = tempfile::tempdir().unwrap();
        let one = tmp.path().join("家/精选");
        let nested = one.join("日语");
        let other = tmp.path().join("车/精选");
        let db = tmp.path().join("test.db");
        fs::create_dir_all(&nested).unwrap();
        fs::create_dir_all(&other).unwrap();
        let files = [
            one.join("first.wav"),
            nested.join("夜.mp3"),
            other.join("夜.mp3"),
            nested.join("夜.lrc"),
            one.join("cover.png"),
        ];
        for (i, file) in files.iter().enumerate() {
            fs::write(file, [i as u8; 13]).unwrap();
        }
        let mut d = Deck::load(Connection::open(&db).unwrap());
        assert_eq!(
            d.add_collections(vec![
                path(&one),
                path(&nested),
                path(&other),
                path(&one.join("."))
            ]),
            3
        );
        assert_eq!(name(&d.s.roots[0]), "精选");
        assert_eq!(name(&d.s.roots[2]), "精选");
        d.install(scan(d.s.roots.clone(), vec![]));
        assert_eq!(d.view.len(), 3);
        d.select_collection(1);
        assert_eq!(d.view.len(), 1);
        let id = d.view[0];
        d.edit(FAV, false);
        d.s.queue = vec![id];
        d.s.pos = 4.;
        d.select_collection(0);
        assert_eq!(d.view.len(), 2);
        d.s.lists.insert("精选".into(), vec![id]);
        assert!(d.detach_collection(&path(&one)));
        assert_eq!(d.collection, None);
        assert_eq!(d.view.len(), 2);
        assert_eq!(d.current(), Some(id));
        assert_eq!(d.s.pos, 4.);
        d.select_collection(1);
        assert_ne!(d.preview(), Some(id));
        assert!(d.detach_collection(&path(&nested)));
        assert_eq!(d.collection, Some(0));
        assert_eq!(d.view.len(), 1);
        assert_eq!(d.current(), None);
        assert!(!d.detach_collection(&path(&nested)));
        assert!(d.detach_collection(&path(&other)));
        assert!(d.view.is_empty());
        drop(d);
        let mut d = Deck::load(Connection::open(&db).unwrap());
        assert!(d.s.roots.is_empty() && d.view.is_empty());
        d.add_collections(vec![path(&nested)]);
        d.install(scan(d.s.roots.clone(), d.tracks.to_vec()));
        assert_eq!(d.view, [id]);
        d.select(FAV);
        assert_eq!(d.view, [id]);
        d.select("精选");
        assert_eq!(d.view, [id]);
        for (i, file) in files.iter().enumerate() {
            assert_eq!(fs::read(file).unwrap(), [i as u8; 13]);
        }
    }

    #[test]
    fn selection_and_copy_keep_originals_and_never_clobber_collisions() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("收藏");
        fs::create_dir_all(out.join("子目录")).unwrap();
        let nested = out.join("子目录/nested.mp3");
        fs::write(&nested, b"inside").unwrap();
        let a = tmp.path().join("重名.wav");
        let b = tmp.path().join("第二首.MP3");
        let cover = tmp.path().join("folder.jpg");
        fs::write(&a, b"new").unwrap();
        fs::write(&b, b"other").unwrap();
        fs::write(&cover, b"cover").unwrap();
        fs::write(out.join("重名.wav"), b"old").unwrap();
        let sources = [
            a.clone(),
            b.clone(),
            a.clone(),
            nested.clone(),
            cover.clone(),
        ];
        let mut progress = vec![];
        let r = copy_into(&out, &sources, |i| progress.push(i));
        assert_eq!((r.copied, r.renamed, r.skipped, r.failed), (2, 1, 2, 1));
        assert_eq!(progress, [1, 2, 3, 4, 5]);
        assert_eq!(copy_into(&out, &sources[..2], |_| {}).skipped, 2);
        assert_eq!(fs::read(&a).unwrap(), b"new");
        assert_eq!(fs::read(&b).unwrap(), b"other");
        assert_eq!(fs::read(out.join("重名.wav")).unwrap(), b"old");
        assert_eq!(fs::read(out.join("重名 (2).wav")).unwrap(), b"new");
        assert_eq!(fs::read(out.join("第二首.MP3")).unwrap(), b"other");
        assert_eq!(fs::read_dir(&out).unwrap().count(), 4);
        assert_eq!(fs::read(nested).unwrap(), b"inside");
        assert_eq!(fs::read(cover).unwrap(), b"cover");
        assert_eq!(
            copy_into(&out.join("missing"), &sources, |_| {}).failed,
            sources.len()
        );
        assert!(!out.join("missing").exists());
    }

    #[test]
    fn simultaneous_imports_do_not_overwrite_each_other() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("target");
        fs::create_dir(&out).unwrap();
        let barrier = std::sync::Barrier::new(5);
        std::thread::scope(|scope| {
            for i in 0..5 {
                let dir = tmp.path().join(i.to_string());
                fs::create_dir(&dir).unwrap();
                let source = dir.join("audio.mp3");
                fs::write(&source, [i; 8192]).unwrap();
                let (barrier, dest) = (&barrier, &out);
                scope.spawn(move || {
                    barrier.wait();
                    assert_eq!(copy_into(dest, &[source], |_| {}).copied, 1);
                });
            }
        });
        let mut found = fs::read_dir(out)
            .unwrap()
            .map(|f| fs::read(f.unwrap().path()).unwrap())
            .collect::<Vec<_>>();
        found.sort();
        assert_eq!(found.len(), 5);
        for (i, bytes) in found.iter().enumerate() {
            assert_eq!(bytes.as_slice(), [i as u8; 8192]);
        }
    }
}
