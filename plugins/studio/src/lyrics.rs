//! Presentation-side client. Format parsing and translation are performed in
//! separately installed workers, never inside the presentation process.
use crate::plugins;
use lyric_api::Bundle;
pub use lyric_api::{Cue, Sheet, Word};
use std::{path::Path, time::Duration};

const MAX: usize = 16 * 1024 * 1024;
pub fn enabled() -> bool {
    plugins::by_kind("lyrics").is_some()
}
pub fn suffixes() -> Vec<String> {
    let mut list: Vec<_> = plugins::current()
        .iter()
        .filter(|p| p.active() && matches!(p.info.kind.as_str(), "lyrics" | "sidecar"))
        .flat_map(|p| p.info.suffixes.clone())
        .collect();
    #[cfg(test)]
    if list.is_empty() {
        list.push("lrc".to_string());
    }
    list.sort_by_key(|s| std::cmp::Reverse(s.len()));
    list
}
fn source(path: &str, manual: Option<&str>) -> Option<Bundle> {
    let mut args = vec!["load", path];
    if let Some(p) = manual {
        args.push(p);
    }
    for p in plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == "lyrics")
    {
        if let Ok(bytes) = p.request(&args, vec![], MAX, Duration::from_secs(4))
            && let Ok(bundle) = serde_json::from_slice::<Bundle>(&bytes)
            && !bundle.sheet.cues.is_empty()
            && bundle.sheet.valid()
        {
            return Some(bundle);
        }
    }
    None
}
pub fn file(path: &Path) -> Option<Sheet> {
    let path = path.to_str()?;
    source(path, Some(path)).map(|b| b.sheet)
}
pub fn load(path: &str, manual: Option<&String>) -> Sheet {
    let Some(mut bundle) = manual
        .and_then(|x| source(path, Some(x)))
        .or_else(|| source(path, None))
        .or_else(|| {
            plugins::current()
                .iter()
                .filter(|p| p.active() && p.info.kind == "sidecar")
                .flat_map(|p| &p.info.suffixes)
                .map(|suffix| Path::new(path).with_extension(suffix))
                .filter(|file| file.is_file())
                .find_map(|file| source(path, Some(file.to_str()?)))
        })
    else {
        return Sheet::default();
    };
    for p in plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == "translation")
    {
        if let Ok(data) = serde_json::to_vec(&bundle)
            && let Ok(bytes) = p.request(&["align", path], data, MAX, Duration::from_secs(3))
            && let Ok(sheet) = serde_json::from_slice::<Sheet>(&bytes)
            && sheet.valid()
            && !sheet.cues.is_empty()
        {
            return sheet;
        }
    }
    for line in &mut bundle.sheet.cues {
        line.secondary.clear()
    }
    bundle.sheet
}
