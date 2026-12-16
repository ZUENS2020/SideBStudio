//! Optional provider bridge. The offline host never sends requests itself.
//! Only a user-enabled provider plus a separate, exact-domain grant can call
//! the restricted worker. No paths, tags other than public track metadata,
//! library history, account state or audio bytes are part of the request.
use super::*;
use crate::{media::Track, platform};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

static GENERATION: AtomicU64 = AtomicU64::new(0);
static REMOTE: Mutex<()> = Mutex::new(());
pub fn invalidate() -> u64 {
    GENERATION.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn metadata(track: &Track) -> Option<Value> {
    let title = track.title.trim();
    let artist = track.artist.trim();
    let album = track.album.trim();
    if title.is_empty()
        || artist.is_empty()
        || artist == "未知艺人"
        || !track.seconds.is_finite()
        || track.seconds <= 0.
        || [title, artist, album].iter().any(|s| {
            s.len() > 640
                || s.contains('\\')
                || s.chars().any(char::is_control)
                || s.starts_with('/')
        })
    {
        return None;
    }
    Some(json!({"title":title,"artist":artist,"album":album,"seconds":track.seconds}))
}
fn signature(dir: &Path, plugin: &plugins::Plugin, meta: &Value) -> PathBuf {
    let data = serde_json::to_vec(&(plugin.info.files.get("main.js"), meta)).unwrap();
    let digest = format!("{:x}", Sha256::digest(&data));
    dir.join(format!("{digest}.json"))
}
fn read<T: serde::de::DeserializeOwned>(file: &Path) -> Option<T> {
    let len = file.symlink_metadata().ok()?.len();
    if len > MAX as u64 {
        return None;
    }
    serde_json::from_reader(fs::File::open(file).ok()?.take(MAX as u64)).ok()
}
fn folder() -> PathBuf {
    platform::home().join("LyricCache").join("歌词")
}
fn lrc_file(meta: &Value) -> PathBuf {
    let mut label = format!(
        "{} - {}",
        meta["artist"].as_str().unwrap_or(""),
        meta["title"].as_str().unwrap_or("")
    );
    label = label
        .chars()
        .map(|c| {
            if r#"\/:*?"<>|"#.contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .take(60)
        .collect();
    let digest = format!("{:x}", Sha256::digest(meta.to_string()));
    folder().join(format!(
        "{} [{}].lrc",
        label.trim_matches([' ', '.']),
        &digest[..10]
    ))
}
fn export(path: &Path, sheet: &Sheet) -> std::io::Result<()> {
    use std::io::Write;
    if path.try_exists()? {
        return Ok(());
    }
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    for cue in sheet
        .cues
        .iter()
        .filter(|c| !c.dots && !c.text.trim().is_empty())
    {
        let ms = (cue.start * 1000.).round() as u64;
        writeln!(
            temp,
            "[{:02}:{:02}.{:03}]{}",
            ms / 60000,
            ms / 1000 % 60,
            ms % 1000,
            cue.text.replace(['\r', '\n'], " ")
        )?;
    }
    match temp.persist_noclobber(path) {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e.error),
    }
}
fn editable(t: &Track, meta: &Value, mut bundle: Bundle) -> Bundle {
    let file = lrc_file(meta);
    let _ = export(&file, &bundle.sheet);
    let tr = file.with_extension("t.lrc");
    if tr.is_file()
        && plugins::by_kind("translation").is_some()
        && let Some(p) = tr.to_str()
        && let Some(result) = super::source(&t.path, Some(p), &lyric_api::Lookup::default())
        && !result.sheet.plain
        && result.sheet.valid()
    {
        bundle.translation = Some(result.sheet);
    }
    bundle
}
pub fn cache_directory() -> PathBuf {
    folder()
}

pub fn cache_files(rows: Vec<Value>) -> std::io::Result<Vec<String>> {
    let dir = folder();
    fs::create_dir_all(&dir)?;
    // Backfill existing provider caches offline. Never query a service on click.
    for p in plugins::current()
        .iter()
        .filter(|p| p.info.kind == "js-provider")
    {
        let root = platform::home().join("LyricCache").join(&p.info.id);
        if !root.is_dir() {
            continue;
        }
        let names: std::collections::HashSet<_> = fs::read_dir(&root)?
            .flatten()
            .map(|e| e.file_name())
            .collect();
        for meta in &rows {
            let key = signature(&root, p, meta);
            if names.contains(key.file_name().unwrap())
                && let Some(b) = read::<Bundle>(&key).filter(cacheable)
            {
                export(&lrc_file(meta), &b.sheet)?;
            }
        }
    }
    list_files(&dir)
}

fn list_files(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Ok(name) = entry.file_name().into_string()
            && name.to_ascii_lowercase().ends_with(".lrc")
        {
            files.push(name);
        }
    }
    files.sort_by_cached_key(|s| s.to_lowercase());
    Ok(files)
}

#[test]
fn directory_lists_only_editable_lyrics() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    for file in ["花火.t.lrc", "花火.lrc", "A.LRC", "ignore.json"] {
        fs::write(dir.join(file), "custom").unwrap();
    }
    fs::create_dir(dir.join("folder.lrc")).unwrap();
    assert_eq!(
        list_files(dir).unwrap(),
        ["A.LRC", "花火.lrc", "花火.t.lrc"]
    );
}

pub fn open_cache(selected: Option<&str>) -> std::io::Result<()> {
    let dir = folder();
    fs::create_dir_all(&dir)?;
    #[cfg(windows)]
    if let Some(name) =
        selected.filter(|s| Path::new(s).file_name() == Some(std::ffi::OsStr::new(s)))
    {
        platform::command("explorer.exe")
            .arg("/select,")
            .arg(dir.join(name))
            .spawn()?;
        return Ok(());
    }
    #[cfg(windows)]
    let cmd = "explorer.exe";
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(not(any(windows, target_os = "macos")))]
    let cmd = "xdg-open";
    platform::command(cmd).arg(dir).spawn()?;
    Ok(())
}
fn cooldown(path: &Path) -> bool {
    read::<u64>(path).is_some_and(|until| until > now())
}
fn cacheable(bundle: &Bundle) -> bool {
    !bundle.sheet.plain
        && !bundle.sheet.cues.is_empty()
        && bundle.sheet.valid()
        && bundle.translation.as_ref().is_none_or(Sheet::valid)
}
pub fn get(t: &Track, token: u64, notice: &mut String) -> Option<(Bundle, String)> {
    let worker = plugins::by_kind("javascript")?;
    let track = metadata(t)?;
    let _lock = REMOTE.lock().ok()?;
    let valid = || GENERATION.load(Ordering::Acquire) == token;
    for plugin in plugins::current()
        .iter()
        .filter(|p| p.active() && p.info.kind == "js-provider")
    {
        if !valid() {
            return None;
        }
        let root = platform::home().join("LyricCache").join(&plugin.info.id);
        let file = signature(&root, plugin, &track);
        let miss = file.with_extension("retry");
        let wait = root.join("cooldown.json");
        if let Some(bundle) = read::<Bundle>(&file).filter(cacheable) {
            return Some((
                editable(t, &track, bundle),
                format!("{} · 已缓存", plugin.info.name),
            ));
        }
        let grants = plugin.grants();
        if grants.is_empty() {
            *notice = "联网未授权，可在设置 → 插件中管理".into();
            continue;
        }
        if cooldown(&miss) || cooldown(&wait) {
            *notice = "暂未匹配到时间轴，稍后再试".into();
            continue;
        }
        let Ok(script) = plugin.script_text() else {
            continue;
        };
        let data = json!({"source":script,"grants":grants,"input":{"api":1,"track":track}});
        if !valid() {
            return None;
        }
        let raw = worker.request(
            &["provider"],
            serde_json::to_vec(&data).ok()?,
            MAX,
            Duration::from_secs(10),
        );
        if !valid() {
            return None;
        }
        let reply = raw
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .unwrap_or_default();
        if let Some(retry) = reply.get("retry_after").and_then(Value::as_u64) {
            let _ = platform::save_json(&wait, &now().saturating_add(retry));
            *notice = "歌词服务繁忙，请稍后再试".into();
        } else if reply.get("missing").and_then(Value::as_bool) == Some(true) {
            let _ = platform::save_json(&miss, &(now() + 6 * 3600));
            *notice = "没有找到可信的时间轴".into();
        } else if let Ok(bundle) = serde_json::from_value::<Bundle>(reply)
            && cacheable(&bundle)
        {
            let _ = platform::save_json(&file, &bundle);
            return Some((editable(t, &track, bundle), plugin.info.name.clone()));
        } else {
            let _ = platform::save_json(&wait, &(now() + 60));
            *notice = "在线歌词暂不可用，保留本地结果".into();
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editable_copy_preserves_the_users_work() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.lrc");
        let sheet = Sheet {
            plain: false,
            cues: vec![Cue {
                start: 62.105,
                text: "朝".into(),
                ..Default::default()
            }],
        };
        export(&path, &sheet).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "[01:02.105]朝\n");
        fs::write(&path, "手动修改").unwrap();
        export(&path, &sheet).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "手动修改");
    }
    #[test]
    fn network_metadata_never_contains_library_paths() {
        let mut t = Track {
            title: "蓝桥".into(),
            artist: "星屿".into(),
            album: "潮汐".into(),
            seconds: 223.5,
            path: "C:/Private/song.flac".into(),
            ..Default::default()
        };
        let m = metadata(&t).unwrap();
        assert_eq!(m.as_object().unwrap().len(), 4);
        assert!(!m.to_string().contains("Private"));
        t.title = "C:\\Secret\\song".into();
        assert!(metadata(&t).is_none());
    }
}
