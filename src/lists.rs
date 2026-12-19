use crate::{deck::*, media::*};
use std::{collections::HashMap, path::Path};

impl Deck {
    pub fn arrange(&mut self, k: &str, name: &str) -> Result<()> {
        let name = name.trim();
        let old = self.kind.clone();
        let custom = !LISTS.contains(&old.as_str());
        if matches!(k, "rename" | "smart" | "copy" | "batch")
            && (name.is_empty() || LISTS.contains(&name))
        {
            return Err("请填写自定义歌单名".into());
        }
        if matches!(k, "rename" | "smart" | "copy")
            && (self.s.lists.contains_key(name) || self.s.rules.contains_key(name))
        {
            return Err("该名称已存在".into());
        }
        if matches!(k, "insert" | "copy" | "batch")
            && (self.view.iter().any(|&id| crate::catalog::online(id))
                || k == "insert"
                    && self
                        .s
                        .queue
                        .first()
                        .is_some_and(|&id| crate::catalog::online(id)))
        {
            return Err("在线队列与本地歌单分开管理".into());
        }
        match k {
            "smart" => {
                if self.query.trim().is_empty() {
                    return Err("先输入搜索条件，例如 ext:ncm & sec>=180".into());
                }
                self.s.rules.insert(name.into(), self.query.clone());
            }
            "copy" => {
                self.s.lists.insert(name.into(), self.view.clone());
            }
            "batch" => {
                if self.s.rules.contains_key(name) {
                    return Err("智能歌单按规则自动更新".into());
                }
                let group = self.s.lists.entry(name.into()).or_default();
                let mut seen = group
                    .iter()
                    .copied()
                    .collect::<std::collections::HashSet<_>>();
                group.extend(self.view.iter().copied().filter(|i| seen.insert(*i)));
            }
            "rename" if custom => {
                if let Some(list) = self.s.lists.remove(&old) {
                    self.s.lists.insert(name.into(), list);
                } else if let Some(q) = self.s.rules.remove(&old) {
                    self.s.rules.insert(name.into(), q);
                }
                self.kind = name.into();
            }
            "delete" if custom => {
                self.s.lists.remove(&old);
                self.s.rules.remove(&old);
                self.kind = ALL.into();
            }
            "up" | "down" => {
                let i = self.preview().ok_or("未选中")?;
                let list = self.s.lists.get_mut(&old).ok_or("请选普通歌单")?;
                let at = list.iter().position(|v| *v == i).ok_or("未找到")?;
                let dest = if k == "up" {
                    at.saturating_sub(1)
                } else {
                    (at + 1).min(list.len() - 1)
                };
                list.swap(at, dest);
                self.focus = dest
            }
            "insert" => {
                let id = self.preview().ok_or("未选中")?;
                self.s
                    .queue
                    .insert((self.s.cursor + 1).min(self.s.queue.len()), id);
                self.bag.clear();
                self.back.clear();
            }
            "unqueue" if old == "播放队列" && self.query.is_empty() => {
                let at = self.focus;
                if at == self.s.cursor && self.current().is_some() {
                    return Err("请先切换当前播放项".into());
                }
                if at < self.s.queue.len() {
                    self.s.queue.remove(at);
                    if at < self.s.cursor {
                        self.s.cursor -= 1
                    }
                    self.bag.clear();
                    self.back.clear();
                }
            }
            _ => return Err("当前列表不支持此操作".into()),
        }
        self.refresh();
        self.save();
        Ok(())
    }
    pub fn export(&self, path: &Path) -> Result<()> {
        use std::io::Write;
        if self
            .view
            .iter()
            .any(|&i| self.tracks[i].path.starts_with(crate::provider::PREFIX))
        {
            return Err("列表包含在线曲目，请选择本地歌曲导出 M3U".into());
        }
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?;
        writeln!(f, "#EXTM3U")?;
        for &i in &self.view {
            writeln!(f, "{}", self.tracks[i].path)?
        }
        Ok(())
    }
    pub fn import(&mut self, path: &Path) -> Result<()> {
        let raw = std::fs::read_to_string(path)?;
        let key = |p: &Path| crate::platform::key(&p.to_string_lossy());
        let map: HashMap<_, _> = self
            .tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.offline)
            .map(|(i, t)| (key(Path::new(&t.path)), i))
            .collect();
        let mut entries = vec![];
        for line in raw.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let p = if line.to_lowercase().starts_with("file") {
                line.split_once('=').map_or(line, |x| x.1)
            } else {
                line
            };
            let full = path.parent().unwrap_or(Path::new("")).join(p);
            if let Some(i) = map.get(&key(&full)) {
                entries.push(*i)
            }
        }
        if entries.is_empty() {
            return Err("没有匹配的本地歌曲，请先添加音乐目录".into());
        }
        let base = path.file_stem().unwrap_or_default().to_string_lossy();
        let mut k = base.to_string();
        let mut n = 1;
        while LISTS.contains(&k.as_str())
            || self.s.lists.contains_key(&k)
            || self.s.rules.contains_key(&k)
        {
            n += 1;
            k = format!("{base} {n}")
        }
        self.s.lists.insert(k.clone(), entries);
        self.select(&k);
        self.save();
        Ok(())
    }
}
#[test]
fn playlists() {
    let mut d = Deck::load(rusqlite::Connection::open_in_memory().unwrap());
    d.install(vec![Track::default(); 2]);
    d.arrange("copy", "原").unwrap();
    d.select("原");
    d.arrange("down", "").unwrap();
    assert_eq!(d.view, [1, 0]);
    d.arrange("rename", "新").unwrap();
    assert!(d.arrange("rename", "全部歌曲").is_err());
    d.arrange("delete", "").unwrap();
    assert_eq!(d.kind, ALL);
}
