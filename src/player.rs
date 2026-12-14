//! Minimal single-folder transport. No playlist database or extension state.
use rodio::{DeviceSinkBuilder, MixerDeviceSink as OutputStream, Player as Sink};
use sideb_engine::{
    media::{self, Result, Track},
    platform::{self, Playback},
};
use std::{
    collections::HashMap,
    fs,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

struct Audio {
    sink: Sink,
    _device: OutputStream,
    offset: f32,
}

pub struct Player {
    pub state: Playback,
    pub tracks: Arc<Vec<Track>>,
    pub index: Option<usize>,
    audio: Option<Audio>,
}

/// Cache tag reads, never the existence of a file. The filesystem is walked
/// on every refresh. Decoder installation/upgrade invalidates its cached tags.
fn fingerprint() -> String {
    let all = sideb_engine::plugins::current();
    let decoders = all
        .iter()
        .filter(|p| p.active() && p.info.kind == "decoder")
        .map(|p| &p.info)
        .collect::<Vec<_>>();
    serde_json::to_string(&(env!("CARGO_PKG_VERSION"), decoders)).unwrap()
}
fn read_index(root: &str, key: &str) -> Option<Vec<Track>> {
    let path = platform::home().join("index.json");
    if fs::metadata(&path).ok()?.len() > 128 * 1024 * 1024 {
        return None;
    }
    let (saved, decoder, tracks): (String, String, Vec<Track>) =
        serde_json::from_slice(&fs::read(path).ok()?).ok()?;
    (saved == root && decoder == key).then_some(tracks)
}
pub fn index(root: &str, old: &[Track], generation: &AtomicU64, ticket: u64) -> Option<Vec<Track>> {
    let hash = fingerprint();
    let warm = if old.is_empty() {
        read_index(root, &hash)
    } else {
        None
    };
    let old = warm.as_deref().unwrap_or(old);
    let cache: HashMap<_, _> = old.iter().map(|t| (platform::key(&t.path), t)).collect();
    let mut files = media::files(root);
    files.sort_by_cached_key(|file| file.to_lowercase());
    let mut rows = Vec::with_capacity(files.len());
    let mut changed = vec![];
    for path in files {
        if generation.load(Ordering::Relaxed) != ticket {
            return None;
        }
        let stamp = fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|v| v.as_millis() as u64)
            .unwrap_or_default();
        if let Some(&old) = cache
            .get(&platform::key(&path))
            .filter(|t| t.stamp == stamp && stamp > 0)
        {
            rows.push(old.clone());
        } else {
            changed.push(rows.len());
            let mut t = media::tags(&path, |_| false);
            t.stamp = stamp;
            rows.push(t);
        }
    }
    media::enrich(&mut rows, &changed, || {
        generation.load(Ordering::Relaxed) != ticket
    });
    if generation.load(Ordering::Relaxed) != ticket {
        return None;
    }
    if rows.as_slice() != old {
        let _ = platform::save_json(&platform::home().join("index.json"), &(root, hash, &rows));
    }
    Some(rows)
}
impl Player {
    pub fn new() -> Self {
        let mut state = Playback::read(&platform::home().join("player.json"));
        state.playing = false;
        Self {
            state,
            tracks: Default::default(),
            index: None,
            audio: None,
        }
    }
    pub fn save(&self) -> Result<()> {
        platform::save_json(
            &platform::home().join("player.json"),
            &Playback {
                playing: false,
                ..self.state.clone()
            },
        )?;
        Ok(())
    }
    pub fn change_root(&mut self, root: String) {
        self.audio = None;
        self.index = None;
        self.tracks = Default::default();
        self.state = Playback {
            root,
            volume: self.state.volume,
            ..Default::default()
        };
    }
    pub fn install(&mut self, tracks: Vec<Track>) {
        let key = platform::key(&self.state.track);
        self.index = tracks.iter().position(|t| platform::key(&t.path) == key);
        if self.index.is_none() {
            self.audio = None;
            self.state.playing = false;
            self.state.seconds = 0.;
            self.state.track = tracks.first().map(|x| x.path.clone()).unwrap_or_default();
            self.index = (!tracks.is_empty()).then_some(0);
        } else if let Some(i) = self.index
            && tracks[i].seconds > 0.
            && self.state.seconds >= tracks[i].seconds
        {
            self.state.seconds = 0.;
        }
        self.tracks = Arc::new(tracks);
    }
    pub fn track(&self) -> Option<&Track> {
        self.index.and_then(|i| self.tracks.get(i))
    }
    pub fn stop(&mut self) {
        if let Some(a) = self.audio.take() {
            self.state.seconds = a.offset + a.sink.get_pos().as_secs_f32();
        }
        self.state.playing = false;
    }
    pub fn choose(&mut self, index: usize, seconds: f32) -> Result<()> {
        let t = self.tracks.get(index).ok_or("当前没有可播放的歌曲")?;
        let mut src = media::decoder(&t.path)?;
        if seconds > 0. {
            src.try_seek(Duration::from_secs_f32(seconds))?;
        }
        let mut device =
            DeviceSinkBuilder::open_default_sink().map_err(|_| "没有可用的音频输出设备")?;
        device.log_on_drop(false);
        let sink = Sink::connect_new(device.mixer());
        sink.set_volume(self.state.volume);
        self.audio = None;
        sink.append(src);
        self.audio = Some(Audio {
            sink,
            _device: device,
            offset: seconds,
        });
        self.index = Some(index);
        self.state.track = t.path.clone();
        self.state.seconds = seconds;
        self.state.playing = true;
        Ok(())
    }
    pub fn toggle(&mut self) -> Result<()> {
        if let Some(a) = &self.audio {
            if a.sink.is_paused() {
                a.sink.play()
            } else {
                a.sink.pause()
            }
            self.state.playing = !a.sink.is_paused();
            self.state.seconds = a.offset + a.sink.get_pos().as_secs_f32();
        } else if let Some(i) = self.index {
            self.choose(i, self.state.seconds)?;
        }
        Ok(())
    }
    pub fn step(&mut self, move_by: i32) -> Result<()> {
        if let Some(i) = self.index {
            self.choose(
                (i as i32 + move_by).rem_euclid(self.tracks.len() as i32) as usize,
                0.,
            )?;
        }
        Ok(())
    }
    pub fn seek(&mut self, ratio: f32) -> Result<()> {
        let duration = self.track().map(|t| t.seconds).unwrap_or_default();
        if duration > 0. {
            let seconds = (duration * ratio.clamp(0., 1.)).min((duration - 0.05).max(0.));
            if let Some(a) = self.audio.as_mut() {
                a.sink.try_seek(Duration::from_secs_f32(seconds))?;
                a.offset = 0.;
            }
            self.state.seconds = seconds;
        }
        Ok(())
    }
    pub fn volume(&mut self, volume: f32) {
        self.state.volume = volume.clamp(0., 1.);
        if let Some(a) = &self.audio {
            a.sink.set_volume(self.state.volume);
        }
    }
    pub fn tick(&mut self) -> Result<bool> {
        if let Some(a) = &self.audio
            && self.state.playing
        {
            if a.sink.empty() {
                self.audio = None;
                self.state.playing = false;
                self.state.seconds = 0.;
                self.step(1)?;
                return Ok(true);
            }
            self.state.seconds = a.offset + a.sink.get_pos().as_secs_f32();
        }
        Ok(false)
    }
    pub fn cache(&self) -> Arc<Vec<Track>> {
        if !self.state.root.is_empty() && Path::new(&self.state.root).is_dir() {
            self.tracks.clone()
        } else {
            Default::default()
        }
    }
}
pub fn time(s: f32) -> String {
    format!("{}:{:02}", s as usize / 60, s as usize % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fake(path: &str) -> Track {
        Track {
            path: path.into(),
            seconds: 20.,
            ..Default::default()
        }
    }
    fn model() -> Player {
        Player {
            state: Playback::default(),
            tracks: Default::default(),
            index: None,
            audio: None,
        }
    }
    #[test]
    fn rescan_preserves_song_by_path() {
        let mut p = model();
        p.install(vec![fake("a"), fake("b")]);
        p.seek(0.25).unwrap();
        p.install(vec![fake("b"), fake("a")]);
        assert_eq!(p.index, Some(1));
        assert_eq!(p.state.seconds, 5.);
        p.install(vec![fake("b")]);
        assert_eq!(p.state.seconds, 0.);
        assert_eq!(p.index, Some(0));
        p.install(vec![]);
        assert_eq!(p.index, None);
        assert!(!p.state.playing);
    }
    #[test]
    fn change_root_does_not_reuse_old_track() {
        let mut p = model();
        p.install(vec![fake("x")]);
        p.volume(0.47);
        p.change_root("dir".into());
        assert!(p.track().is_none());
        assert_eq!(p.state.volume, 0.47);
        assert_eq!(p.state.track, "");
    }
}
