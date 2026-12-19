//! Presentation-side client. Format parsing and translation are performed in
//! separately installed workers, never inside the presentation process.
use crate::plugins;
use crate::plugins::Kind;
mod online;
use lyric_api::Bundle;
pub use lyric_api::{Cue, Sheet, Word};
pub use online::{
    Action as CacheAction, cache_directory, cache_files, invalidate, is_current_request,
    manage_cache, metadata as cache_metadata, open_cache,
};
use std::{path::Path, time::Duration};

const MAX: usize = 16 * 1024 * 1024;
pub fn enabled() -> bool {
    plugins::has(Kind::Lyrics)
}
pub fn suffixes() -> Vec<String> {
    let mut list: Vec<_> = plugins::current()
        .iter()
        .filter(|p| {
            p.active() && matches!(p.info.kind, Kind::Lyrics | Kind::Sidecar | Kind::JsLyrics)
        })
        .flat_map(|p| p.info.suffixes.clone())
        .collect();
    #[cfg(test)]
    if list.is_empty() {
        list.push("lrc".to_string());
    }
    list.sort_by_key(|s| std::cmp::Reverse(s.len()));
    list
}
fn source(path: &str, manual: Option<&str>, lookup: &lyric_api::Lookup) -> Option<Bundle> {
    let mut fallback = None;
    let request = serde_json::to_vec(lookup).unwrap_or_default();
    let mut args = vec!["load", path];
    if let Some(p) = manual {
        args.push(p);
    }
    for p in plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == Kind::Lyrics)
    {
        if let Ok(bytes) = p.request(&args, request.clone(), MAX, Duration::from_secs(4))
            && let Ok(bundle) = serde_json::from_slice::<Bundle>(&bytes)
            && !bundle.sheet.cues.is_empty()
            && bundle.sheet.valid()
        {
            if !bundle.sheet.plain || manual.is_some() {
                return Some(bundle);
            }
            fallback.get_or_insert(bundle);
        }
    }
    let current = plugins::current();
    for p in current
        .iter()
        .filter(|p| p.active() && p.info.kind == Kind::JsLyrics)
    {
        let Some(worker) = p.info.javascript(&current) else {
            continue;
        };
        for suffix in &p.info.suffixes {
            let file = if let Some(name) = manual {
                if !name.ends_with(&format!(".{suffix}")) {
                    continue;
                }
                std::path::PathBuf::from(name)
            } else {
                Path::new(path).with_extension(suffix)
            };
            let Ok(meta) = file.symlink_metadata() else {
                continue;
            };
            if !meta.file_type().is_file() || meta.len() > 1_048_576 {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(file) else {
                continue;
            };
            let Ok(source) = p.script_text() else {
                continue;
            };
            let data = serde_json::json!({"source":source,"input":{"api":2,"text":text}});
            if let Ok(raw) = worker.request(
                &["lyrics"],
                serde_json::to_vec(&data).ok()?,
                MAX,
                Duration::from_secs(3),
            ) && let Ok(bundle) = serde_json::from_slice::<Bundle>(&raw)
                && !bundle.sheet.cues.is_empty()
                && bundle.sheet.valid()
            {
                if !bundle.sheet.plain || manual.is_some() {
                    return Some(bundle);
                }
                fallback.get_or_insert(bundle);
            }
        }
    }
    fallback
}
pub fn file(path: &Path) -> Option<Sheet> {
    let path = path.to_str()?;
    source(path, Some(path), &Default::default()).map(|b| b.sheet)
}
pub fn load(path: &str, manual: Option<&String>) -> Sheet {
    let t = crate::media::Track {
        path: path.into(),
        ..Default::default()
    };
    resolve(&t, manual, "", None).0
}
pub fn resolve(
    track: &crate::media::Track,
    manual: Option<&String>,
    directory: &str,
    online: Option<u64>,
) -> (Sheet, String) {
    let path = &track.path;
    let lookup = lyric_api::Lookup {
        title: track.title.clone(),
        artist: track.artist.clone(),
        directory: directory.to_owned(),
    };
    let bound = manual.and_then(|file| source(path, Some(file), &lookup));
    let forced = bound.is_some();
    let mut best = bound.or_else(|| source(path, None, &lookup));
    if !forced && best.as_ref().is_none_or(|b| b.sheet.plain) {
        for suffix in plugins::current()
            .iter()
            .filter(|p| p.active() && p.info.kind == Kind::Sidecar)
            .flat_map(|p| &p.info.suffixes)
        {
            let file = Path::new(path).with_extension(suffix);
            if file.is_file()
                && let Some(extra) = source(path, file.to_str(), &lookup)
            {
                if !extra.sheet.plain {
                    best = Some(extra);
                    break;
                }
                best.get_or_insert(extra);
            }
        }
    }
    let mut notice = String::from("未找到匹配的歌词");
    let mut owner = if forced {
        "手动指定".to_owned()
    } else {
        "本地".to_owned()
    };
    if !forced
        && best.as_ref().is_none_or(|b| b.sheet.plain)
        && !path.starts_with(crate::provider::PREFIX)
        && let Some(token) = online
        && let Some((bundle, name)) = online::get(track, token, &mut notice)
    {
        best = Some(bundle);
        owner = name;
    }
    let Some(mut bundle) = best else {
        return (Default::default(), notice);
    };
    let timing = if bundle.sheet.plain {
        "纯文本"
    } else if bundle.sheet.cues.iter().any(|c| !c.words.is_empty()) {
        "逐字"
    } else {
        "逐行"
    };
    let status = format!("{owner} · {timing}");
    for p in plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == Kind::Translation)
    {
        if let Ok(data) = serde_json::to_vec(&bundle)
            && let Ok(bytes) = p.request(&["align", path], data, MAX, Duration::from_secs(3))
            && let Ok(sheet) = serde_json::from_slice::<Sheet>(&bytes)
            && sheet.valid()
            && !sheet.cues.is_empty()
        {
            return (sheet, status);
        }
    }
    for line in &mut bundle.sheet.cues {
        line.secondary.clear()
    }
    (bundle.sheet, status)
}
