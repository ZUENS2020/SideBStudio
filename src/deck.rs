use crate::{audio::*, media::*};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::PathBuf,
    sync::atomic::Ordering,
    time::Duration,
};
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub volume: f32,
    pub mode: usize,
    pub pos: f32,
    pub queue: Vec<usize>,
    pub cursor: usize,
    pub lists: BTreeMap<String, Vec<usize>>,
    pub history: Vec<usize>,
    pub counts: HashMap<usize, u32>,
    pub eq: [i32; 10],
    pub roots: Vec<String>,
    pub device: String,
    pub speed: i32,
    pub lyric_offset: i32,
    pub rules: BTreeMap<String, String>,
}
pub struct Deck {
    pub tracks: Vec<Track>,
    pub s: Session,
    pub view: Vec<usize>,
    pub focus: usize,
    pub kind: String,
    pub query: String,
    pub audio: Option<Audio>,
    pub gains: Gains,
    pub error: String,
    pub offset: f32,
    pub db: Connection,
    pub lines: Vec<(f32, String)>,
    pub bag: Vec<usize>,
    pub back: Vec<usize>,
    pub effect: Option<String>,
}
pub fn home() -> PathBuf {
    let dir = std::env::var_os("SIDEB_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            let p = std::env::current_exe().ok()?.parent()?.to_path_buf();
            p.join("portable.flag").exists().then(|| p.join("Data"))
        })
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("SideBStudio")
        });
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
pub const ALL: &str = "全部歌曲";
pub const FAV: &str = "我喜欢的";
pub const LISTS: [&str; 6] = [ALL, FAV, "播放队列", "最近播放", "常听歌曲", "最近添加"];
pub fn clock(s: f32) -> String {
    format!("{:02}:{:02}", s as usize / 60, s as usize % 60)
}
pub fn label(t: &Track) -> String {
    format!("{}   /   {}", t.artist, t.album)
}
pub fn scan(roots: Vec<String>, old: Vec<Track>) -> Vec<Track> {
    let mut map: HashMap<_, _> = old
        .iter()
        .enumerate()
        .map(|(i, t)| (t.path.to_lowercase(), i))
        .collect();
    let mut data = old;
    for root in roots {
        let mut all = files(&root);
        all.sort();
        for p in all {
            let stamp = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|x| x.as_millis() as u64)
                .unwrap_or(0);
            let id = *map.entry(p.to_lowercase()).or_insert(data.len());
            if data.get(id).is_some_and(|t| t.stamp == stamp) {
                continue;
            }
            let mut t = track(&p);
            t.stamp = stamp;
            if id == data.len() {
                data.push(t)
            } else {
                data[id] = t
            }
        }
    }
    data
}
impl Deck {
    pub fn new() -> Self {
        Self::load(Connection::open(home().join("library.sqlite")).unwrap())
    }
    pub fn load(db: Connection) -> Self {
        db.execute_batch("CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY,v TEXT NOT NULL)")
            .unwrap();
        let read = |k: &str| {
            db.query_row("SELECT v FROM kv WHERE k=?", [k], |r| r.get::<_, String>(0))
                .unwrap_or_default()
        };
        let mut tracks: Vec<Track> = serde_json::from_str(&read("tracks")).unwrap_or_default();
        let mut s: Session = serde_json::from_str(&read("session")).unwrap_or_else(|_| Session {
            volume: 0.35,
            ..Default::default()
        });
        if s.roots.is_empty() && std::path::Path::new("E:/CloudMusic").is_dir() {
            s.roots.push("E:/CloudMusic".into())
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
        let gains = Gains::default();
        for (a, b) in gains.iter().zip(s.eq) {
            a.store(b, Ordering::Relaxed)
        }
        let mut d = Self {
            tracks,
            s,
            view: vec![],
            focus: 0,
            kind: ALL.into(),
            query: String::new(),
            audio: None,
            gains,
            error: String::new(),
            offset: 0.,
            db,
            lines: vec![],
            bag: vec![],
            back: vec![],
            effect: None,
        };
        d.refresh();
        if let Some(i) = d.current() {
            d.focus = i;
            d.lines = lyrics(&d.tracks[i].path)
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
        if let Err(e) = self.write("session", &self.s) {
            self.error = e.to_string()
        }
    }
    pub fn install(&mut self, t: Vec<Track>) {
        if let Err(e) = self.write("tracks", &t) {
            self.error = e.to_string()
        }
        self.tracks = t;
        self.refresh();
        self.save()
    }
    pub fn current(&self) -> Option<usize> {
        self.s
            .queue
            .get(self.s.cursor)
            .copied()
            .filter(|i| *i < self.tracks.len())
    }
    pub fn preview(&self) -> Option<usize> {
        self.view.get(self.focus).copied()
    }
    pub fn refresh(&mut self) {
        let mut list = match self.kind.as_str() {
            ALL => (0..self.tracks.len()).collect(),
            "播放队列" => self.s.queue.clone(),
            "最近播放" => self.s.history.clone(),
            "常听歌曲" => {
                let mut a: Vec<_> = self.s.counts.keys().copied().collect();
                a.sort_by_key(|k| (std::cmp::Reverse(self.s.counts[k]), *k));
                a
            }
            "最近添加" => (0..self.tracks.len()).rev().take(100).collect(),
            k => self.s.lists.get(k).cloned().unwrap_or_default(),
        };
        if let Some(rule) = self.s.rules.get(&self.kind) {
            let rule = rule.to_lowercase();
            list = (0..self.tracks.len())
                .filter(|i| {
                    crate::lists::matches(
                        &self.tracks[*i],
                        &rule,
                        *self.s.counts.get(i).unwrap_or(&0),
                    )
                })
                .collect()
        }
        let q = self.query.trim().to_lowercase();
        list.retain(|i| {
            self.tracks.get(*i).is_some_and(|t| {
                q.is_empty() || crate::lists::matches(t, &q, *self.s.counts.get(i).unwrap_or(&0))
            })
        });
        self.view = list;
        self.focus = self.focus.min(self.view.len().saturating_sub(1))
    }
    pub fn browse(&mut self, n: i32) {
        if !self.view.is_empty() {
            self.focus = (self.focus as i32 + n).rem_euclid(self.view.len() as i32) as usize
        }
    }
    pub fn select(&mut self, k: &str) {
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
    pub fn play_view(&mut self, i: usize) -> Result<()> {
        if i >= self.view.len() {
            return Ok(());
        }
        self.start(self.view[i], 0.)?;
        self.s.queue = self.view.clone();
        self.s.cursor = i;
        self.focus = i;
        self.bag.clear();
        self.back.clear();
        self.save();
        Ok(())
    }
    fn start(&mut self, i: usize, pos: f32) -> Result<()> {
        let t = self.tracks.get(i).ok_or("missing track")?;
        let audio = Audio::start(
            &t.path,
            pos,
            self.s.volume,
            self.gains.clone(),
            self.effect.as_deref(),
            &self.s.device,
        );
        let mut err = String::new();
        let audio = match audio {
            Err(e) if self.effect.is_some() => {
                err = format!("VST3 已旁路 / {e}");
                self.effect = None;
                Audio::start(
                    &t.path,
                    pos,
                    self.s.volume,
                    self.gains.clone(),
                    None,
                    &self.s.device,
                )?
            }
            r => r?,
        };
        audio.sink.set_speed(self.speed());
        self.audio = Some(audio);
        self.lines = lyrics(&t.path);
        self.offset = pos;
        self.s.pos = pos;
        self.error = err;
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
        let mut j = (self.s.cursor as i32 + delta).rem_euclid(n as i32) as usize;
        if self.s.mode == 2 && n > 1 {
            if delta < 0 {
                j = self.back.pop().unwrap_or(j)
            } else {
                if self.bag.is_empty() {
                    use rand::seq::SliceRandom;
                    self.bag = (0..n).filter(|i| *i != self.s.cursor).collect();
                    self.bag.shuffle(&mut rand::rng())
                }
                self.back.push(self.s.cursor);
                j = self.bag.pop().unwrap()
            }
        }
        let i = self.s.queue[j];
        self.start(i, 0.)?;
        self.s.cursor = j;
        if let Some(k) = self.view.iter().position(|v| *v == i) {
            self.focus = k
        }
        self.save();
        Ok(())
    }
    pub fn speed(&self) -> f32 {
        (1. + self.s.speed as f32 * 0.05).clamp(0.5, 2.)
    }
    pub fn playing(&self) -> bool {
        self.audio.as_ref().is_some_and(|a| !a.sink.is_paused())
    }
    pub fn toggle(&mut self) -> Result<()> {
        if let Some(a) = &self.audio {
            if a.sink.is_paused() {
                a.sink.play()
            } else {
                a.sink.pause();
                self.save()
            }
            Ok(())
        } else if let Some(i) = self.current() {
            self.start(i, self.s.pos)
        } else {
            self.play_view(self.focus)
        }
    }
    pub fn tick(&mut self) -> Result<()> {
        if let Some(a) = &self.audio {
            if a.sink.empty() {
                self.audio = None;
                self.s.pos = 0.;
                if self.s.mode == 1 {
                    return self.toggle();
                }
                return self.skip(1);
            }
            self.s.pos = self.offset + a.sink.get_pos().as_secs_f32();
        }
        Ok(())
    }
    pub fn seek(&mut self, ratio: f32) -> Result<()> {
        if let Some(i) = self.current() {
            let pos = ratio.clamp(0., 0.999) * self.tracks[i].seconds;
            if let Some(a) = &self.audio {
                a.sink.try_seek(Duration::from_secs_f32(pos))?;
                self.offset = 0.
            }
            self.s.pos = pos;
        }
        Ok(())
    }
    pub fn volume(&mut self, v: f32) {
        self.s.volume = v.clamp(0., 1.);
        if let Some(a) = &self.audio {
            a.sink.set_volume(self.s.volume)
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
            "queued" => {
                let j = n as usize;
                if let Some(&id) = self.s.queue.get(j) {
                    self.start(id, 0.)?;
                    self.s.cursor = j;
                    self.bag.clear();
                    self.back.clear();
                    self.save();
                }
            }
            "verse" => {
                if let (Some(i), Some((t, _))) = (self.current(), self.lines.get(n as usize)) {
                    self.seek(
                        ((*t - self.s.lyric_offset as f32 / 1000.)
                            / self.tracks[i].seconds.max(1.))
                        .clamp(0., 1.),
                    )?
                }
            }
            "jump" => {
                if let Some(i) = self.current() {
                    let time = self.s.pos + self.s.lyric_offset as f32 / 1000.;
                    let j = self.lines.partition_point(|x| x.0 <= time);
                    if let Some((t, _)) = self.lines.get(j) {
                        self.seek(
                            (*t - self.s.lyric_offset as f32 / 1000.)
                                / self.tracks[i].seconds.max(1.),
                        )?
                    }
                }
            }
            "step" => self.browse(n),
            "play" => self.play_view(n as usize)?,
            "toggle" => self.toggle()?,
            "next" => self.skip(n)?,
            "mode" => {
                self.s.mode = (self.s.mode + 1) % 3;
                self.save()
            }
            "fav" => {
                let rm = self
                    .s
                    .lists
                    .get(FAV)
                    .is_some_and(|l| self.preview().is_some_and(|i| l.contains(&i)));
                self.edit(FAV, rm)
            }
            "add" => {
                if let Some(i) = self.preview() {
                    self.s.queue.push(i);
                    self.bag.clear();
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
        self.save()
    }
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
