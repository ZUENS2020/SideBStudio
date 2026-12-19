//! Session-scoped, read-only folder handles. The script never sees a path.
use super::*;
use crate::{media, source_queue::MAX_PAGE};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
};

pub(super) struct Directory {
    root: PathBuf,
    handles: Mutex<BTreeMap<String, PathBuf>>,
    page: Mutex<Option<(String, Vec<PathBuf>)>>,
}

impl Directory {
    pub fn new(path: &Path) -> Result<Self> {
        let root = path.canonicalize()?;
        if !root.is_dir() {
            return Err("请选择文件夹".into());
        }
        Ok(Self {
            root,
            handles: Default::default(),
            page: Default::default(),
        })
    }
    fn lookup(&self, key: &str) -> Result<PathBuf> {
        if key == "root" {
            return Ok(self.root.clone());
        }
        let path = self
            .handles
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or("未知文件标识")?;
        if !path.canonicalize()?.starts_with(&self.root) {
            return Err("文件已移出授权目录".into());
        }
        Ok(path)
    }
    pub fn file(&self, key: &str) -> Result<File> {
        let path = self.lookup(key)?;
        if !path.is_file() || !playable(&path) {
            return Err("无法读取此文件".into());
        }
        let file = File::open(&path)?;
        if !file.metadata()?.is_file() || !path.canonicalize()?.starts_with(&self.root) {
            return Err("文件已变化".into());
        }
        Ok(file)
    }
    pub fn list(&self, key: &str, offset: usize) -> Result<Value> {
        let path = self.lookup(key)?;
        let mut cache = self.page.lock().unwrap();
        if offset == 0 || cache.as_ref().is_none_or(|(k, _)| k != key) {
            let mut entries = Vec::new();
            for entry in fs::read_dir(&path)? {
                let entry = entry?;
                let t = entry.file_type()?;
                if t.is_dir() || (t.is_file() && playable(&entry.path())) {
                    if entries.len() == 100_000 {
                        return Err("单个目录超过十万项".into());
                    }
                    entries.push(entry.file_name().into());
                }
            }
            entries.sort_unstable();
            *cache = Some((key.to_owned(), entries));
        }
        let entries = &cache.as_ref().unwrap().1;
        let mut rows = Vec::new();
        let mut handles = self.handles.lock().unwrap();
        for name in entries.iter().skip(offset).take(MAX_PAGE) {
            let entry = path.join(name);
            let folder = entry.is_dir();
            let id = format!(
                "{:x}",
                <sha2::Sha256 as sha2::Digest>::digest(entry.as_os_str().as_encoded_bytes())
            );
            if handles.len() >= 100_000 && !handles.contains_key(&id) {
                return Err("请重新挂载目录".into());
            }
            handles.insert(id.clone(), entry);
            rows.push(json!({"type":if folder{"folder"}else{"track"},"key":id,
                "title":name.to_string_lossy(),"icon":if folder{"folder"}else{"music"}}));
        }
        let more = offset.saturating_add(rows.len()) < entries.len();
        if !more {
            *cache = None
        }
        Ok(json!({"rows":rows,"more":more}))
    }
}
fn playable(p: &Path) -> bool {
    media::STANDARD.contains(&media::extension(p).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handles_are_scoped_and_paged() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("音乐");
        fs::create_dir(&nested).unwrap();
        for i in 0..65 {
            fs::write(nested.join(format!("{i:02}.wav")), b"audio").unwrap();
        }
        fs::write(nested.join("notes.txt"), b"not media").unwrap();
        let d = Directory::new(dir.path()).unwrap();
        let root = d.list("root", 0).unwrap();
        let key = root["rows"][0]["key"].as_str().unwrap();
        let page = d.list(key, 0).unwrap();
        assert_eq!(page["more"], true);
        let last = d.list(key, 64).unwrap();
        assert_eq!(last["rows"].as_array().unwrap().len(), 1);
        let file = last["rows"][0]["key"].as_str().unwrap();
        assert!(d.file(file).is_ok());
        assert!(d.file("../secret").is_err());
        assert!(Directory::new(dir.path()).unwrap().file(file).is_err());
    }
}
