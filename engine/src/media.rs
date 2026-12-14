//! Basic file discovery and playback. Optional decoders announce their suffixes
//! in packages. The built-in reader never launches an implicit fallback tool.
use crate::plugins::{self, Plugin};
use lofty::{file::AudioFile, prelude::*};
use rodio::Source;
use serde::{Deserialize, Serialize};
use std::{fs::File, path::Path, time::Duration};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Track {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub seconds: f32,
    pub stamp: u64,
    #[serde(default)]
    pub embedded: Option<bool>,
    #[serde(default)]
    pub sidecar: bool,
    #[serde(default)]
    pub offline: bool,
}

pub const STANDARD: &[&str] = &[
    "mp3", "mp2", "flac", "ogg", "oga", "wav", "wave", "m4a", "mp4", "aac", "aif", "aiff", "alac",
    "caf",
];
pub fn extension(p: &Path) -> String {
    p.extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub fn supported(p: &Path) -> bool {
    let ext = extension(p);
    STANDARD.contains(&ext.as_str())
        || plugins::current()
            .iter()
            .any(|p| p.active() && p.info.kind == "decoder" && p.info.extensions.contains(&ext))
}
fn adapters(path: &str) -> Vec<Plugin> {
    let ext = extension(Path::new(path));
    plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == "decoder" && p.info.extensions.contains(&ext))
        .cloned()
        .collect()
}

pub fn decoder(path: &str) -> Result<Box<dyn Source<Item = i16> + Send>> {
    let adapters = adapters(path);
    let native = STANDARD.contains(&extension(Path::new(path)).as_str());
    let mut reason = "此格式没有已启用的解码插件".to_owned();
    for fallback in [false, true] {
        if fallback && native {
            match crate::native::Native::open(File::open(path)?) {
                Ok(d) => return Ok(Box::new(d)),
                Err(e) => reason = format!("音频读取失败 · {e}"),
            }
        }
        for p in adapters.iter().filter(|p| p.info.fallback == fallback) {
            match crate::pipe::Pipe::spawn(p.clone(), path, Duration::ZERO) {
                Ok(s) => return Ok(Box::new(s)),
                Err(e) => reason = format!("{} · {e}", p.info.name),
            }
        }
    }
    Err(reason.into())
}
pub fn track(path: &str) -> Track {
    track_tagged(path, |_| false)
}
pub fn track_tagged(path: &str, flag: impl FnOnce(&lofty::tag::Tag) -> bool) -> Track {
    let mut t = Track {
        path: path.into(),
        embedded: Some(false),
        title: Path::new(path)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        ..Default::default()
    };
    if STANDARD.contains(&extension(Path::new(path)).as_str())
        && let Ok(v) = lofty::read_from_path(path)
    {
        t.seconds = v.properties().duration().as_secs_f32();
        if let Some(tag) = v.primary_tag().or(v.first_tag()) {
            t.embedded = Some(flag(tag));
            if let Some(title) = tag.title().filter(|s| !s.trim().is_empty()) {
                t.title = title.into();
            }
            t.artist = tag.artist().unwrap_or_default().into_owned();
            t.album = tag.album().unwrap_or_default().into_owned();
        }
    }
    for p in adapters(path) {
        if p.info.fallback && t.seconds > 0. {
            continue;
        }
        if let Ok(raw) = p.request(&["probe", path], vec![], 64 * 1024, Duration::from_secs(6))
            && let Ok(meta) = serde_json::from_slice::<Track>(&raw)
        {
            if !meta.title.is_empty() {
                t.title = meta.title;
            }
            if !meta.artist.is_empty() {
                t.artist = meta.artist;
            }
            if !meta.album.is_empty() {
                t.album = meta.album;
            }
            if (0.0..=86400.).contains(&meta.seconds) {
                t.seconds = meta.seconds;
            }
            break;
        }
    }
    t
}
pub fn cover(path: &str) -> Option<image::RgbImage> {
    let p = Path::new(path);
    let bytes = lofty::read_from_path(p)
        .ok()
        .and_then(|v| {
            v.primary_tag()
                .or(v.first_tag())?
                .pictures()
                .first()
                .map(|p| p.data().to_vec())
        })
        .or_else(|| {
            adapters(path).iter().find_map(|worker| {
                worker
                    .request(
                        &["art", path],
                        vec![],
                        32 * 1024 * 1024,
                        Duration::from_secs(5),
                    )
                    .ok()
                    .filter(|b| !b.is_empty())
            })
        });
    let img = bytes
        .and_then(|b| image::load_from_memory(&b).ok())
        .or_else(|| {
            [
                p.with_extension("jpg"),
                p.with_extension("png"),
                p.with_file_name("cover.jpg"),
                p.with_file_name("folder.jpg"),
            ]
            .iter()
            .find_map(|x| image::open(x).ok())
        })?;
    Some(img.thumbnail(640, 640).to_rgb8())
}

pub fn files(root: &str) -> Vec<String> {
    catalog(root, |_| {})
}
pub fn catalog(root: &str, mut inspect: impl FnMut(&Path)) -> Vec<String> {
    let plugins = plugins::current();
    let extensions = plugins
        .iter()
        .filter(|p| p.active() && p.info.kind == "decoder")
        .flat_map(|p| p.info.extensions.iter())
        .collect::<std::collections::HashSet<_>>();
    let base = Path::new(root);
    let skip: Vec<_> = plugins
        .iter()
        .filter(|p| p.active())
        .flat_map(|p| &p.info.skip_with_marker)
        .filter(|(file, _)| base.join(file).is_file())
        .map(|(_, name)| base.join(name))
        .collect();
    walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.depth() != 1 || !skip.iter().any(|p| p == e.path()))
        .flatten()
        .filter(|e| {
            if !e.file_type().is_file() {
                return false;
            }
            let ext = extension(e.path());
            if STANDARD.contains(&ext.as_str()) || extensions.contains(&ext) {
                return true;
            }
            inspect(e.path());
            false
        })
        .filter_map(|e| e.into_path().into_os_string().into_string().ok())
        .collect()
}
pub fn check(path: &str) -> Result<()> {
    let mut d = decoder(path)?;
    let count = d.sample_rate() as usize * d.channels() as usize / 4;
    if d.by_ref().take(count).count() != count {
        return Err("short".into());
    }
    d.try_seek(Duration::from_secs(7))?;
    if d.next().is_none() {
        return Err("seek EOF".into());
    }
    Ok(())
}
