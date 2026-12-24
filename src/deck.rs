use crate::{audio::*, media::*};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    sync::atomic::Ordering,
};

#[path = "play_order.rs"]
mod play_order;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub volume: f32,
    pub mode: usize,
    pub pos: f32,
    pub queue: Vec<usize>,
    pub cursor: usize,
    /// Original position of each occurrence in the visible shuffled queue.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) original_order: Vec<usize>,
    pub lists: BTreeMap<String, Vec<usize>>,
    pub history: Vec<usize>,
    pub counts: HashMap<usize, u32>,
    pub eq: [i32; 10],
    pub roots: Vec<String>,
    pub folders_collapsed: bool,
    pub playlists_collapsed: bool,
    pub device: String,
    pub speed: i32,
    pub lyric_offset: i32,
    pub lyric_files: BTreeMap<String, String>,
    pub lyric_directory: String,
    pub hide_translation: bool,
    pub clear_lyrics: bool,
    pub lyric_zoom: i32,
    pub still: bool,
    /// -2 static, -1 gentle, 0 normal, 1 lively. Zero is also the default for older profiles.
    pub flow: i8,
    pub rules: BTreeMap<String, String>,
}
pub struct Deck {
    pub tracks: crate::catalog::Catalog,
    pub window: crate::source_queue::Window,
    pub s: Session,
    pub view: Vec<usize>,
    pub collections: Vec<Vec<usize>>,
    pub collection: Option<usize>,
    pub focus: usize,
    pub kind: String,
    pub query: String,
    pub audio: Option<Audio>,
    pub loader: Option<std::sync::mpsc::Sender<Open>>,
    ticket: u64,
    transfer: Option<crate::streaming::Cancel>,
    restored_ticket: Option<u64>,
    original_track: Option<usize>,
    pending: Option<(usize, bool)>,
    pub gains: Gains,
    pub error: String,
    interrupted: Option<usize>,
    pub db: Connection,
    pub sheet: crate::lyrics::Sheet,
    pub lyric_id: Option<usize>,
    pub lyric_note: String,
    pub lyric_online: bool,
    /// Clearing a download should not refill it until another playback starts.
    pub lyrics_cleared: Option<usize>,
    pub revision: u64,
    pub queue_revision: u64,
    pub effect: Option<String>,
}
pub use crate::platform::home;
pub const ALL: &str = "全部歌曲";
pub const FAV: &str = "我喜欢的";
pub const LISTS: [&str; 6] = [ALL, FAV, "播放队列", "最近播放", "常听歌曲", "最近添加"];
pub fn clock(s: f32) -> String {
    format!("{:02}:{:02}", s as usize / 60, s as usize % 60)
}
pub fn performer(t: &Track) -> &str {
    match t.artist.trim() {
        "" => "未知艺人",
        name => name,
    }
}
pub fn label(t: &Track) -> String {
    let artist = performer(t);
    match t.album.trim() {
        "" => artist.into(),
        album if album == t.title.trim() => artist.into(),
        album => format!("{artist}   /   {album}"),
    }
}

#[test]
fn track_label_has_no_orphan_separator() {
    let mut t = Track::default();
    assert_eq!(label(&t), "未知艺人");
    t.artist = "杜鹃".into();
    t.album = "  ".into();
    assert_eq!(label(&t), "杜鹃");
    t.album = "夏日".into();
    assert_eq!(label(&t), "杜鹃   /   夏日");
    t.title = t.album.clone();
    assert_eq!(label(&t), "杜鹃");
}
pub fn scan(mut roots: Vec<String>, old: Vec<Track>) -> Vec<Track> {
    use crate::platform::key;
    crate::collections::unique(&mut roots);
    let suffixes = crate::lyrics::suffixes();
    let mut map: HashMap<_, _> = old
        .iter()
        .enumerate()
        .map(|(i, t)| (std::path::PathBuf::from(key(&t.path)), i))
        .collect();
    let mut data = old;
    for t in &mut data {
        // Only files enumerated by a current source may become visible again.
        t.offline = true;
    }
    for root in roots {
        let mut lyrics = std::collections::HashSet::<String>::new();
        let mut all = catalog(&root, |file| {
            let Some(path) = file.to_str() else { return };
            for suffix in &suffixes {
                if let Some(split) = path.len().checked_sub(suffix.len() + 1)
                    && path.as_bytes().get(split) == Some(&b'.')
                    && path[split + 1..].eq_ignore_ascii_case(suffix)
                {
                    lyrics.insert(key(&path[..split]));
                    break;
                }
            }
        });
        all.sort();
        let mut changed = vec![];
        for p in all {
            let id = *map
                .entry(std::path::PathBuf::from(key(&p)))
                .or_insert(data.len());
            if data.get(id).is_some_and(|t| !t.offline) {
                continue; // Already scanned through an overlapping folder.
            }
            let stamp = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|x| x.as_millis() as u64)
                .unwrap_or(0);
            let sidecar = !lyrics.is_empty()
                && lyrics.contains(&key(&std::path::Path::new(&p)
                    .with_extension("")
                    .to_string_lossy()));
            if let Some(t) = data.get_mut(id)
                && t.stamp == stamp
                && t.embedded.is_some()
            {
                t.sidecar = sidecar;
                t.offline = false;
                continue;
            }
            changed.push(id);
            let mut t = tags(&p, |tag| {
                tag.get_string(&lofty::tag::ItemKey::Lyrics)
                    .is_some_and(|x| !x.trim().is_empty())
            });
            t.sidecar = sidecar;
            t.stamp = stamp;
            if id == data.len() {
                data.push(t)
            } else {
                t.path.clone_from(&data[id].path);
                data[id] = t
            }
        }
        enrich(&mut data, &changed, || false);
    }
    data
}
impl Default for Deck {
    fn default() -> Self {
        Self::new()
    }
}

impl Deck {
    pub fn new() -> Self {
        let dir = home();
        std::fs::create_dir_all(&dir).expect("data directory");
        Self::load(Connection::open(dir.join("library.sqlite")).unwrap())
    }
    pub fn load(db: Connection) -> Self {
        db.execute_batch("CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY,v TEXT NOT NULL)")
            .unwrap();
        // Deserialize while SQLite owns the row, without duplicating the entire library.
        fn read<T: serde::de::DeserializeOwned>(db: &Connection, key: &str) -> Option<T> {
            db.query_row("SELECT v FROM kv WHERE k=?", [key], |row| {
                Ok(serde_json::from_str(row.get_ref(0)?.as_str()?).ok())
            })
            .ok()
            .flatten()
        }
        let mut tracks: Vec<Track> = read(&db, "tracks").unwrap_or_default();
        let mut s: Session = read(&db, "session").unwrap_or_else(|| Session {
            volume: 0.35,
            ..Default::default()
        });
        if let Ok(library) = std::env::var("SIDEB_TEST_LIBRARY")
            && std::env::var_os("SIDEB_HOME").is_some()
            && s.roots.is_empty()
        {
            s.roots.push(library);
        }
        for t in &mut tracks {
            if t.path.starts_with(crate::provider::PREFIX) || !supported(t.path.as_ref()) {
                t.offline = true;
            }
        }
        if std::env::args().any(|a| a == "--demo") {
            let count = if std::env::args().any(|x| x == "--large") {
                100000
            } else {
                10000
            };
            tracks = (0..count)
                .map(|i| Track {
                    title: format!("Summer Radio  {i:05}"),
                    artist: "SIDE B".into(),
                    ..Default::default()
                })
                .collect();
            s = Session::default()
        }
        crate::collections::unique(&mut s.roots);
        let gains = Gains::default();
        for (a, b) in gains.iter().zip(s.eq) {
            a.store(b, Ordering::Relaxed)
        }
        let mut d = Self {
            original_track: s.queue.get(s.cursor).copied(),
            restored_ticket: None,
            tracks: tracks.into(),
            window: Default::default(),
            s,
            view: vec![],
            collections: Vec::new(),
            collection: None,
            focus: 0,
            kind: ALL.into(),
            query: String::new(),
            audio: None,
            loader: None,
            ticket: 0,
            transfer: None,
            pending: None,
            gains,
            error: String::new(),
            interrupted: None,
            db,
            sheet: Default::default(),
            lyric_id: None,
            lyric_note: String::new(),
            lyric_online: false,
            lyrics_cleared: None,
            revision: 0,
            queue_revision: 0,
            effect: None,
        };
        d.index_collections();
        d.repair_queue();
        d.refresh();
        if let Some(i) = d.current() {
            d.focus = d.view.iter().position(|id| *id == i).unwrap_or(0);
        }
        d
    }
    pub fn write<T: Serialize>(&self, k: &str, v: &T) -> Result<()> {
        if !std::env::args().any(|a| a == "--demo") {
            self.db.execute(
                "INSERT OR REPLACE INTO kv VALUES(?,?)",
                params![k, serde_json::to_string(v)?],
            )?;
        }
        Ok(())
    }
    pub fn save(&mut self) {
        // A remote queue has no meaning after the account session ends.
        let remote = self
            .s
            .queue
            .first()
            .is_some_and(|&i| crate::catalog::online(i));
        let snapshot = remote.then(|| {
            (
                std::mem::take(&mut self.s.queue),
                std::mem::take(&mut self.s.original_order),
                std::mem::take(&mut self.s.cursor),
                std::mem::take(&mut self.s.pos),
            )
        });
        let saved = self.write("session", &self.s);
        if let Some((queue, order, cursor, pos)) = snapshot {
            self.s.queue = queue;
            self.s.original_order = order;
            self.s.cursor = cursor;
            self.s.pos = pos;
        }
        if let Err(e) = saved {
            self.error = e.to_string()
        }
    }
    pub fn install(&mut self, t: Vec<Track>) {
        if let Err(e) = self.write("tracks", &t) {
            self.error = e.to_string()
        }
        self.tracks.local = t;
        self.index_collections();
        self.repair_queue();
        self.refresh();
        self.save()
    }
    pub(crate) fn repair_queue(&mut self) {
        let current = self.current();
        self.s
            .retain_queue(|i| self.tracks.get(i).is_some_and(|t| !t.offline));
        self.prepare_order();
        if current != self.current() {
            self.interrupted = None;
            self.s.pos = 0.;
            self.pending = None;
            if let Some(previous) = self.transfer.take() {
                previous.stop();
            }
            self.audio = None;
        }
    }
    pub fn current(&self) -> Option<usize> {
        self.s
            .queue
            .get(self.s.cursor)
            .copied()
            .filter(|i| self.tracks.get(*i).is_some())
    }
    pub fn preview(&self) -> Option<usize> {
        self.view.get(self.focus).copied()
    }
    /// The playing track takes precedence over the library selection.
    pub fn current_or_preview(&self) -> Option<usize> {
        self.current().or_else(|| self.preview())
    }
    pub fn refresh_lyric_filter(&mut self) {
        let tests_lyrics =
            |q: &str| q.contains("有歌词") || q.to_ascii_lowercase().contains("has:lyrics");
        if tests_lyrics(&self.query)
            || self
                .s
                .rules
                .get(&self.kind)
                .is_some_and(|q| tests_lyrics(q))
        {
            self.refresh()
        }
    }
    pub fn listed_lyrics(&self, t: &Track) -> bool {
        (cfg!(test) || crate::lyrics::enabled()) && self.has_lyrics(t)
    }

    pub fn has_lyrics(&self, t: &Track) -> bool {
        t.sidecar || t.embedded == Some(true) || self.s.lyric_files.contains_key(&t.path)
    }
    fn source_ids(&self) -> Vec<usize> {
        match self.kind.as_str() {
            ALL => self
                .collection
                .and_then(|i| self.collections.get(i))
                .cloned()
                .unwrap_or_else(|| (0..self.tracks.len()).collect()),
            "播放队列" => self.s.queue.clone(),
            "最近播放" => self.s.history.clone(),
            "常听歌曲" => {
                let mut a: Vec<_> = self.s.counts.keys().copied().collect();
                a.sort_by_key(|k| (std::cmp::Reverse(self.s.counts[k]), *k));
                a
            }
            "最近添加" => (0..self.tracks.len()).rev().take(100).collect(),
            k => self.s.lists.get(k).cloned().unwrap_or_default(),
        }
    }

    pub fn refresh(&mut self) {
        use crate::query::Query;
        let rule = self.s.rules.get(&self.kind).map(|r| r.to_lowercase());
        let query = self.query.trim().to_lowercase();
        let filters = [
            rule.as_deref().map(Query::parse),
            (!query.is_empty()).then(|| Query::parse(&query)),
        ];
        let lyrics_enabled = std::cell::LazyCell::new(|| cfg!(test) || crate::lyrics::enabled());
        let keep = |&i: &usize| {
            let Some(track) = self.tracks.get(i).filter(|t| !t.offline) else {
                return false;
            };
            let plays = || self.s.counts.get(&i).copied().unwrap_or_default();
            let lyrics = || *lyrics_enabled && self.has_lyrics(track);
            filters
                .iter()
                .flatten()
                .all(|filter| filter.matches(track, plays, lyrics))
        };
        self.view = if rule.is_some() {
            (0..self.tracks.len()).filter(keep).collect()
        } else {
            let mut ids = self.source_ids();
            ids.retain(keep);
            ids
        };
        self.focus = self.focus.min(self.view.len().saturating_sub(1))
    }
    pub fn browse(&mut self, n: i32) {
        if !self.view.is_empty() {
            self.focus = (self.focus as i32 + n).rem_euclid(self.view.len() as i32) as usize
        }
    }
    pub fn select(&mut self, k: &str) {
        self.collection = None;
        self.kind = k.into();
        self.focus = 0;
        self.refresh()
    }
    pub fn edit(&mut self, name: &str, remove: bool) {
        let Some(i) = self.preview() else { return };
        let k = name.trim();
        if self.s.rules.contains_key(k) {
            self.error = "智能歌单按规则自动更新".into();
            return;
        }
        if k.is_empty() || (k != FAV && LISTS.contains(&k)) {
            return;
        }
        if self.tracks[i].path.starts_with(crate::provider::PREFIX) {
            return;
        }
        let list = self.s.lists.entry(k.into()).or_default();
        if remove {
            list.retain(|x| *x != i)
        } else if !list.contains(&i) {
            list.push(i)
        }
        if self.kind == k {
            self.refresh()
        }
        self.save()
    }
    pub fn load_sheet(&mut self, id: Option<usize>) {
        self.sheet = id
            .and_then(|i| self.tracks.get(i))
            .map(|t| {
                crate::lyrics::resolve(
                    t,
                    self.s.lyric_files.get(&t.path),
                    &self.s.lyric_directory,
                    None,
                )
                .0
            })
            .unwrap_or_default();
        self.lyric_id = id;
        self.revision = self.revision.wrapping_add(1);
    }
    pub fn playback_time(&self) -> f32 {
        self.audio
            .as_ref()
            .filter(|_| self.playing())
            .map(Audio::position)
            .unwrap_or(self.s.pos)
    }
    pub fn favorite(&self, id: usize) -> bool {
        let Some(t) = self.tracks.get(id) else {
            return false;
        };
        if let Some((mount, track)) = crate::provider::split(&t.path) {
            return crate::provider::session(mount).is_some_and(|s| s.liked(track));
        }
        self.s.lists.get(FAV).is_some_and(|l| l.contains(&id))
    }
    pub fn index_online(&mut self, items: Vec<Track>) -> Vec<usize> {
        items.into_iter().map(|t| self.tracks.insert(t)).collect()
    }
    pub fn prune_online(&mut self) {
        if !self.tracks.has_remote() {
            return;
        }
        let mounts: std::collections::HashSet<_> = crate::provider::accounts()
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        let previous = self.current();
        self.tracks
            .prune(|path| crate::provider::split(path).is_some_and(|(m, _)| mounts.contains(m)));
        if previous.is_some_and(|i| self.tracks.get(i).is_none()) {
            if let Some(previous) = self.transfer.take() {
                previous.stop();
            }
            self.window.clear();
            self.audio = None;
            self.pending = None;
            self.s.pos = 0.;
        }
        self.repair_queue();
        self.refresh();
    }
    pub fn play_source(&mut self, items: Vec<Track>, index: usize) -> Result<()> {
        self.play_source_window(items, index, None)
    }
    pub fn play_source_window(
        &mut self,
        items: Vec<Track>,
        index: usize,
        page: Option<(&str, &str, &crate::source_queue::Pagination)>,
    ) -> Result<()> {
        if index >= items.len()
            || items
                .iter()
                .any(|t| crate::provider::split(&t.path).is_none())
        {
            return Err("来源曲目无效".into());
        }
        let ids = self.index_online(items);
        self.start(ids[index], 0.)?;
        match page {
            Some((mount, key, pages)) => self.window.begin(mount, key, pages),
            None => self.window.clear(),
        }
        self.replace_queue(ids, index);
        self.save();
        Ok(())
    }
    pub fn play_view(&mut self, i: usize) -> Result<()> {
        if i >= self.view.len() {
            return Ok(());
        }
        if let Some(slot) = self.existing_slot(i) {
            self.play_queued(slot)?;
            self.focus = i;
            return Ok(());
        }
        self.start_view(i, self.s.mode)
    }
    fn start(&mut self, i: usize, pos: f32) -> Result<()> {
        let t = self.tracks.get(i).ok_or("missing track")?;
        if self.current() != Some(i) {
            // Invalidate the previous song even while the new decoder is opening.
            crate::lyrics::invalidate();
        }
        self.ticket = self.ticket.wrapping_add(1);
        // A replay (including repeat-one) gets a fresh attempt. Audio
        // completion and regular UI refreshes must not schedule another.
        self.lyric_online = false;
        self.lyrics_cleared = None;
        if let Some(previous) = self.transfer.take() {
            previous.stop();
        }
        self.transfer = t
            .path
            .starts_with(crate::provider::PREFIX)
            .then(crate::streaming::Cancel::default);
        let mut req = Open {
            transfer: self.transfer.clone(),
            ticket: self.ticket,
            id: i,
            pos,
            path: t.path.clone(),
            gains: self.gains.clone(),
            effect: self.effect.clone(),
            device: self.s.device.clone(),
            old: None,
        };
        if let Some(loader) = &self.loader {
            if let Some(a) = self.audio.take() {
                a.sink.pause();
                req.old = Some(a);
            }
            self.pending = Some((i, true));
            if loader.send(req).is_err() {
                self.pending = None;
                return Err("音频工作线程已退出".into());
            }
            self.s.pos = pos;
            self.clear_old_lyrics(i);
            return Ok(());
        }
        self.apply(req.prepare(), true)
    }
    fn clear_old_lyrics(&mut self, i: usize) {
        if self.lyric_id != Some(i) {
            self.lyric_id = None;
            self.sheet = Default::default();
        }
    }
    pub fn accept_audio(&mut self, ready: Ready) {
        if ready.ticket != self.ticket || self.pending.map(|p| p.0) != Some(ready.id) {
            std::thread::spawn(move || drop(ready));
            return;
        }
        let (_, play) = self.pending.take().unwrap();
        if self.current() != Some(ready.id) {
            std::thread::spawn(move || drop(ready));
            return;
        }
        if let Err(e) = self.apply(ready, play) {
            self.error = e.to_string();
        }
    }
    fn apply(&mut self, ready: Ready, play: bool) -> Result<()> {
        let Ready {
            id: i,
            pos,
            audio,
            warning,
            ..
        } = ready;
        let audio = audio?;
        audio.sink.set_speed(self.speed());
        audio.set_volume(self.s.volume);
        if !warning.is_empty() {
            self.effect = None;
        }
        if play && !audio.disconnected() {
            audio.sink.play();
        }
        self.audio = Some(audio);
        self.clear_old_lyrics(i);
        self.s.pos = pos;
        if self.pause_on_disconnect() {
            return Ok(());
        }
        self.interrupted = None;
        self.error = warning;
        if self.restored_ticket.take() == Some(self.ticket) {
            return Ok(());
        }
        if crate::catalog::online(i) {
            return Ok(());
        }
        self.s.history.retain(|x| *x != i);
        self.s.history.insert(0, i);
        *self.s.counts.entry(i).or_default() += 1;
        Ok(())
    }
    pub fn skip(&mut self, delta: i32) -> Result<()> {
        let n = self.s.queue.len();
        if n == 0 {
            return self.play_view(self.focus);
        }
        if self.window.defer(self.s.cursor, n, delta, self.s.mode == 2) {
            return Ok(());
        }
        let j = (self.s.cursor as i64 + i64::from(delta)).rem_euclid(n as i64) as usize;
        self.play_queued(j)
    }
    fn play_queued(&mut self, j: usize) -> Result<()> {
        let Some(&i) = self.s.queue.get(j) else {
            return Ok(());
        };
        self.start(i, 0.)?;
        self.s.cursor = j;
        if self.kind == "播放队列" && self.query.is_empty() {
            self.focus = j;
        } else if let Some(k) = self.view.iter().position(|v| *v == i) {
            self.focus = k
        }
        self.save();
        Ok(())
    }
    pub fn speed(&self) -> f32 {
        (1. + self.s.speed as f32 * 0.05).clamp(0.5, 2.)
    }
    pub fn playing(&self) -> bool {
        self.pending.is_some_and(|p| p.1)
            || self.audio.as_ref().is_some_and(|a| !a.sink.is_paused())
    }
    pub fn resume_update(&mut self, expected: Option<&str>) -> Result<()> {
        let i = self.current().ok_or("原曲不可用，已暂停")?;
        if self.original_track != Some(i)
            || expected.is_some_and(|path| path != self.tracks[i].path.as_str())
        {
            return Err("原曲不可用，已暂停".into());
        }
        self.restored_ticket = Some(self.ticket.wrapping_add(1));
        self.start(i, self.s.pos)
    }
    // Invalid streams can still own a driver thread. Pause and save on the
    // deck thread, but never join that thread from a window event.
    pub fn pause_on_disconnect(&mut self) -> bool {
        let Some(audio) = self.audio.take_if(|a| a.disconnected()) else {
            return false;
        };
        audio.sink.pause();
        self.s.pos = audio.position();
        self.interrupted = self.current();
        if let Some(transfer) = self.transfer.take() {
            transfer.stop();
        }
        std::thread::spawn(move || drop(audio));
        self.error = "音频输出已断开，播放已暂停".into();
        self.save();
        true
    }

    pub fn toggle(&mut self) -> Result<()> {
        let was_playing = self.playing();
        if self.pause_on_disconnect() && was_playing {
            return Ok(());
        }
        if !self.playing() {
            self.lyric_online = false;
        }
        if let Some((_, play)) = &mut self.pending {
            *play = !*play;
            return Ok(());
        }
        if let Some(a) = &mut self.audio {
            if a.sink.is_paused() {
                a.check_progress();
                a.sink.play()
            } else {
                a.sink.pause();
                self.s.pos = a.position();
                self.save()
            }
            Ok(())
        } else if let Some(i) = self.current() {
            if self.interrupted == Some(i) {
                // Reopening this endpoint continues the same history entry.
                self.restored_ticket = Some(self.ticket.wrapping_add(1));
            }
            self.start(i, self.s.pos)
        } else {
            self.play_view(self.focus)
        }
    }
    fn end_of_queue(&self) -> bool {
        self.s.mode == 3
            && !self.window.remaining()
            && self.s.cursor.saturating_add(1) >= self.s.queue.len()
    }
    pub fn tick(&mut self) -> Result<()> {
        let Some(audio) = self.audio.as_mut() else {
            return Ok(());
        };
        audio.check_progress();
        // A disconnected source can drain its sink. Never treat that as an
        // ordinary end of track, even in repeat-one or shuffle mode.
        let ended = audio.sink.empty();
        if audio.disconnected() {
            self.pause_on_disconnect();
            return Ok(());
        }
        if !ended {
            self.s.pos = audio.position();
            if audio.seek_failed() {
                return Err("当前音频无法跳转到指定位置".into());
            }
            return Ok(());
        }
        self.audio = None;
        self.s.pos = 0.;
        if self.end_of_queue() {
            self.save();
            return Ok(());
        }
        if self.s.mode == 1 {
            return self.toggle();
        }
        self.skip(1)
    }
    pub fn seek(&mut self, ratio: f32) -> Result<()> {
        if let Some(i) = self.current() {
            let pos = ratio.clamp(0., 0.999) * self.tracks[i].seconds;
            if !pos.is_finite() || pos < 0. {
                return Err("无效的播放位置".into());
            }
            if let Some((_, play)) = self.pending {
                let cleared = self.lyrics_cleared;
                self.start(i, pos)?;
                self.lyrics_cleared = cleared;
                self.pending = Some((i, play));
                return Ok(());
            }
            self.pause_on_disconnect();
            if let Some(a) = &self.audio {
                a.seek(pos);
            }
            self.s.pos = pos;
        }
        Ok(())
    }
    pub fn volume(&mut self, v: f32) {
        self.s.volume = v.clamp(0., 1.);
        if let Some(a) = &self.audio {
            a.set_volume(self.s.volume)
        }
    }
    pub fn action(&mut self, cmd: &str, n: i32) -> Result<()> {
        match cmd {
            "speed" => {
                self.s.speed = if n == 0 {
                    0
                } else {
                    (self.s.speed + n).clamp(-10, 20)
                };
                if let Some(a) = &self.audio {
                    a.sink.set_speed(self.speed())
                }
            }
            "delay" => {
                self.s.lyric_offset = if n == 0 {
                    0
                } else {
                    (self.s.lyric_offset + n).clamp(-30000, 30000)
                }
            }
            "queued" => self.play_queued(n as usize)?,
            "verse" | "jump" => {
                let id = self.current_or_preview();
                if self.lyric_id != id {
                    self.load_sheet(id);
                }
                if !self.sheet.plain {
                    let time = self.playback_time() + self.s.lyric_offset as f32 / 1000.;
                    let j = if cmd == "jump" {
                        self.sheet.cues.partition_point(|c| c.start <= time)
                    } else {
                        n as usize
                    };
                    if let Some(c) = self.sheet.cues.get(j) {
                        let pos = (c.start - self.s.lyric_offset as f32 / 1000.).max(0.);
                        if self.current().is_none() {
                            self.play_view(self.focus)?
                        }
                        if let Some(i) = self.current() {
                            self.seek(pos / self.tracks[i].seconds.max(1.))?
                        }
                    }
                }
            }
            "step" => self.browse(n),
            "play" => self.play_view(n as usize)?,
            "toggle" => self.toggle()?,
            "next" => self.skip(n)?,
            "mode" => self.set_mode((self.s.mode + 1) % 4),
            "fav" => {
                let rm = self
                    .s
                    .lists
                    .get(FAV)
                    .is_some_and(|l| self.preview().is_some_and(|i| l.contains(&i)));
                self.edit(FAV, rm)
            }
            "add" => {
                if self
                    .s
                    .queue
                    .first()
                    .is_some_and(|&id| crate::catalog::online(id))
                    || self.preview().is_some_and(crate::catalog::online)
                {
                    return Err("在线队列与本地歌单分开管理".into());
                }
                if let Some(i) = self.preview() {
                    self.s.enqueue(i, false);
                    if self.kind == "播放队列" {
                        self.refresh()
                    }
                    self.save()
                }
            }
            "volume" => self.volume(n as f32 / 100.),
            "seek" => self.seek(n as f32 / 1000.)?,
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Deck {
    fn drop(&mut self) {
        if let Some(previous) = self.transfer.take() {
            previous.stop();
        }
        self.save()
    }
}
#[test]
fn restore_library_from_sqlite_rows() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(
        r#"CREATE TABLE kv(k TEXT PRIMARY KEY,v TEXT NOT NULL);
        INSERT INTO kv VALUES('tracks','[{"path":"夜行.Mp3","title":"夜行","seconds":90.0},{"path":"silent.unknown"}]');
        INSERT INTO kv VALUES('session','{"queue":[0],"cursor":0,"pos":27.25,"lists":{"朝":[0]}}');"#,
    ).unwrap();
    let deck = Deck::load(db);
    assert_eq!(deck.tracks[0].title, "夜行");
    assert!(!deck.tracks[0].offline);
    assert!(deck.tracks[1].offline);
    assert_eq!(deck.s.lists["朝"], [0]);
    assert_eq!(deck.current(), Some(0));
    assert_eq!(deck.s.pos, 27.25);
}

#[test]
fn retry_missing_lyrics_on_replay_and_resume_but_not_pause() {
    let mut d = Deck::load(Connection::open_in_memory().unwrap());
    d.install(vec![Track::default()]);
    d.s.queue = vec![0];
    let (tx, _rx) = std::sync::mpsc::channel();
    d.loader = Some(tx);
    d.lyric_id = Some(0);
    d.lyric_online = true;
    d.start(0, 0.).unwrap();
    assert!(!d.lyric_online);
    d.lyric_online = true;
    d.toggle().unwrap();
    assert!(d.lyric_online);
    d.toggle().unwrap();
    assert!(!d.lyric_online);
    d.lyrics_cleared = Some(0);
    d.seek(0.5).unwrap();
    assert_eq!(d.lyrics_cleared, Some(0));
    d.toggle().unwrap();
    d.toggle().unwrap();
    assert_eq!(d.lyrics_cleared, Some(0));
    d.skip(1).unwrap();
    assert_eq!(d.lyrics_cleared, None);
}

#[test]
fn cycle_order_and_stop_only_at_the_end() {
    let mut d = Deck::load(Connection::open_in_memory().unwrap());
    d.install(vec![Track::default(); 3]);
    d.s.queue = vec![0, 1, 2];
    d.s.cursor = 2;
    d.s.mode = 0;
    for mode in [1, 2, 3, 0] {
        d.action("mode", 0).unwrap();
        assert_eq!(d.s.mode, mode);
        assert_eq!(d.end_of_queue(), mode == 3);
        assert_eq!(d.current(), Some(2));
        if mode != 2 {
            assert_eq!(d.s.queue, [0, 1, 2]);
        } else {
            assert_eq!(d.s.cursor, 0);
        }
    }
    d.s.mode = 3;
    d.s.cursor = 1;
    assert!(!d.end_of_queue());
}

#[test]
fn preview_and_library_do_not_touch_queue() {
    let mut d = Deck::load(Connection::open_in_memory().unwrap());
    d.install(vec![Track::default(); 4]);
    d.s.queue = vec![0, 2, 0];
    d.browse(3);
    d.edit("春", false);
    d.select("春");
    assert_eq!(d.preview(), Some(3));
    assert_eq!(d.current(), Some(0));
    d.edit("春", true);
    assert_eq!(d.preview(), None);
    assert_eq!(d.s.queue, [0, 2, 0]);
}

#[test]
fn sidecar_filter_tracks_new_and_removed_files_without_retagging_audio() {
    let root = std::env::temp_dir().join(format!(
        "sideb-index-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let song = root.join("Station.夜行.mp3");
    let lrc = song.with_extension("LRC");
    std::fs::write(&song, b"metadata fixture").unwrap();
    let roots = vec![root.to_string_lossy().into_owned()];
    let first = scan(roots.clone(), vec![]);
    let stamp = first[0].stamp;
    let alternate = roots[0].replace('\\', "/");
    let again = scan(vec![alternate], first.clone());
    assert_eq!(again.len(), 1);
    assert_eq!(again[0].path, first[0].path);
    assert!(!first[0].sidecar);
    std::fs::write(&lrc, b"[00:00]test").unwrap();
    let second = scan(roots.clone(), first);
    assert!(second[0].sidecar);
    assert_eq!(second[0].stamp, stamp);
    std::fs::remove_file(lrc).unwrap();
    let mut d = Deck::load(Connection::open_in_memory().unwrap());
    d.install(scan(roots, second));
    d.query = "has:lyrics".into();
    d.refresh();
    assert!(d.view.is_empty());
    d.s.lyric_files.insert(
        song.to_string_lossy().into_owned(),
        "user-selected.ttml".into(),
    );
    d.refresh_lyric_filter();
    assert_eq!(d.view, [0]);
    std::fs::remove_file(song).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
fn smart_filter_intersects_search_without_changing_queue() {
    let mut d = Deck::load(Connection::open_in_memory().unwrap());
    d.tracks = ["夜", "夜空", "夜曲", "Day"]
        .into_iter()
        .enumerate()
        .map(|(i, title)| Track {
            title: title.into(),
            sidecar: i != 1,
            offline: i == 2,
            ..Default::default()
        })
        .collect();
    d.s.queue = vec![3, 0];
    d.kind = "smart".into();
    d.s.rules.insert(d.kind.clone(), "HAS:LYRICS".into());
    d.query = " 夜 ".into();
    d.refresh();
    assert_eq!(d.view, [0]);
    assert_eq!(d.current_or_preview(), Some(3));
    d.query.clear();
    d.refresh();
    assert_eq!(d.view, [0, 3]);
    assert_eq!(d.s.queue, [3, 0]);
}

#[cfg(test)]
mod update_tests {
    use super::*;
    #[test]
    fn queue_repair_never_autoplays_another_track() {
        for (path, expected) in [("A.mp3", 0), ("A.unknown-format", 1)] {
            let mut d = Deck::load(Connection::open_in_memory().unwrap());
            d.write(
                "tracks",
                &vec![
                    Track {
                        path: path.into(),
                        ..Default::default()
                    },
                    Track {
                        path: "B.mp3".into(),
                        ..Default::default()
                    },
                ],
            )
            .unwrap();
            d.s.queue = vec![0, 1];
            d.s.cursor = 0;
            d.s.pos = 37.;
            d.save();
            d.audio = None;
            d.save();
            let mut restored = Deck::load(std::mem::replace(
                &mut d.db,
                Connection::open_in_memory().unwrap(),
            ));
            assert_eq!(restored.current(), Some(expected));
            if expected == 0 {
                assert_eq!(restored.s.pos, 37.);
                assert!(restored.resume_update(Some("different.mp3")).is_err());
            } else {
                assert!(restored.resume_update(None).is_err());
            }
            assert!(!restored.playing());
        }
    }
}

#[test]
fn remote_favorites_never_fall_back_to_local_favorites() {
    let mut d = Deck::load(Connection::open_in_memory().unwrap());
    d.tracks = vec![
        Track {
            path: "song.mp3".into(),
            ..Default::default()
        },
        Track {
            path: "sideb-source:test/123/456".into(),
            ..Default::default()
        },
    ]
    .into();
    d.view = vec![0, 1];
    d.edit(FAV, false);
    d.focus = 1;
    d.edit(FAV, false);
    assert_eq!(d.s.lists[FAV], [0]);
    assert!(d.favorite(0));
    assert!(!d.favorite(1));
    assert!(scan(vec![], d.tracks.to_vec())[1].offline);
}

#[test]
fn switching_source_tracks_ignores_stale_loads_and_keeps_queue_order() {
    let mut deck = Deck::load(Connection::open_in_memory().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    deck.loader = Some(tx);
    let tracks = |mount: &str| {
        (1..=3)
            .map(|id| Track {
                path: format!("sideb-source:test/{mount}/{id}"),
                ..Default::default()
            })
            .collect()
    };
    deck.play_source(tracks("one"), 1).unwrap();
    let stale = rx.recv().unwrap();
    assert_eq!(stale.path, "sideb-source:test/one/2");
    deck.skip(1).unwrap();
    assert_eq!(rx.recv().unwrap().path, "sideb-source:test/one/3");
    deck.skip(-1).unwrap();
    let latest = rx.recv().unwrap();
    assert_eq!(latest.id, stale.id);
    deck.accept_audio(Ready {
        id: stale.id,
        ticket: stale.ticket,
        pos: 0.,
        audio: Err("stale".into()),
        warning: String::new(),
    });
    assert_ne!(deck.error, "stale");
    assert_eq!(deck.pending, Some((latest.id, true)));
    deck.play_source(tracks("two"), 0).unwrap();
    assert_eq!(rx.recv().unwrap().path, "sideb-source:test/two/1");
    assert_eq!(deck.s.queue.len(), 3);
    assert!(
        deck.s
            .queue
            .iter()
            .all(|i| deck.tracks[*i].path.starts_with("sideb-source:test/two/"))
    );
}

#[test]
fn cloud_queue_does_not_rewrite_or_pollute_local_library() {
    let mut d = Deck::load(Connection::open_in_memory().unwrap());
    let (tx, _rx) = std::sync::mpsc::channel();
    d.loader = Some(tx);
    d.install(vec![Track {
        path: "local.wav".into(),
        ..Default::default()
    }]);
    d.db.execute_batch("CREATE TRIGGER protect BEFORE INSERT ON kv WHEN NEW.k='tracks' BEGIN SELECT RAISE(FAIL,'local rewrite'); END;").unwrap();
    d.play_source(
        vec![Track {
            path: "sideb-source:test/a/1".into(),
            ..Default::default()
        }],
        0,
    )
    .unwrap();
    d.refresh();
    assert_eq!(d.view, [0]);
    assert_eq!(d.tracks.len(), 1);
    assert!(d.current().is_some());
    let saved: String =
        d.db.query_row("SELECT v FROM kv WHERE k='session'", [], |r| r.get(0))
            .unwrap();
    assert!(
        serde_json::from_str::<Session>(&saved)
            .unwrap()
            .queue
            .is_empty()
    );
    d.prune_online();
    assert!(d.s.queue.is_empty());
    assert!(d.pending.is_none());
}
