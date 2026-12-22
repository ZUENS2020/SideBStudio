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
pub fn is_current_request(token: u64) -> bool {
    GENERATION.load(Ordering::Acquire) == token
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
fn edited_translation(t: &Track, path: &Path) -> Option<Sheet> {
    if !path.is_file() || !plugins::has(Kind::Translation) {
        return None;
    }
    let result = super::source(&t.path, Some(path.to_str()?), &lyric_api::Lookup::default())?;
    (!result.sheet.plain && result.sheet.valid()).then_some(result.sheet)
}

fn editable(t: &Track, meta: &Value, mut bundle: Bundle) -> Bundle {
    let file = lrc_file(meta);
    let _ = export(&file, &bundle.sheet);
    if let Some(edited) = edited_translation(t, &file.with_extension("t.lrc")) {
        bundle.translation = Some(edited);
    }
    bundle
}
pub fn cache_directory() -> PathBuf {
    folder()
}

use plugins::capabilities::{SourceKey, providers};
#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    key: SourceKey,
    label: String,
    version: String,
    fetched: u64,
    bundle: Bundle,
}

pub struct CacheSource {
    pub label: String,
    pub key: String,
}
pub struct CacheEntry {
    pub name: String,
    pub index: Option<usize>,
    pub origin: String,
    pub retry: bool,
}
pub struct CachePage {
    pub sources: Vec<CacheSource>,
    pub rows: Vec<CacheEntry>,
}

#[path = "cache.rs"]
mod cache;
use cache::{Cache, Entry};
fn route_id(key: &SourceKey) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(key).unwrap()))
}
pub fn cache_files(rows: Vec<(usize, Value)>) -> std::io::Result<CachePage> {
    let dir = folder();
    fs::create_dir_all(&dir)?;
    let current = plugins::current();
    let routes = providers(&current);
    let sources = routes
        .iter()
        .map(|r| CacheSource {
            key: route_id(&r.key()),
            label: r.label(),
        })
        .collect();
    let known: std::collections::HashMap<_, _> = rows
        .into_iter()
        .map(|(i, meta)| (lrc_file(&meta), i))
        .collect();
    let mut origins = Cache::open(dir.parent().unwrap())?.origins()?;
    let rows = list_files(&dir)?
        .into_iter()
        .map(|name| {
            let path = dir.join(&name);
            let index = known.get(&path).copied();
            let saved = origins.remove(&name);
            let retry = index.is_some()
                && saved.as_ref().is_some_and(|s| {
                    routes
                        .iter()
                        .any(|r| r.key() == s.0 && r.source.supports("lyrics.refresh"))
                });
            let origin = saved.map(|s| s.1).unwrap_or_default();
            CacheEntry {
                name,
                index,
                origin,
                retry,
            }
        })
        .collect();
    Ok(CachePage { sources, rows })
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

pub fn open_cache() -> std::io::Result<()> {
    let dir = folder();
    fs::create_dir_all(&dir)?;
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
pub enum Action {
    Delete,
    Refresh,
    Choose(String),
}

#[derive(Clone, Copy)]
enum Intent<'a> {
    Auto(u64),
    Supplement(u64, &'a Sheet),
    Manual(&'a Action),
}
impl Intent<'_> {
    fn current(self) -> bool {
        match self {
            Self::Auto(token) | Self::Supplement(token, _) => is_current_request(token),
            Self::Manual(_) => true,
        }
    }
}

pub(super) struct Hit {
    pub bundle: Bundle,
    pub label: String,
    pub cached: bool,
}

pub(super) fn get(t: &Track, token: u64, notice: &mut String) -> Option<Hit> {
    lookup(t, metadata(t)?, Intent::Auto(token), notice, || {})
}

pub(super) fn supplement(
    t: &Track,
    token: u64,
    original: &Sheet,
    on_fetch: impl FnOnce(),
) -> Option<(Sheet, String)> {
    let hit = lookup(
        t,
        metadata(t)?,
        Intent::Supplement(token, original),
        &mut String::new(),
        on_fetch,
    )?;
    Some((hit.bundle.sheet, hit.label))
}

impl Saved {
    fn active(&self, snapshot: &[plugins::Plugin]) -> bool {
        // Reuse local data after a source is split out of a multi-source package.
        // Only the exact source and domain set match. No network grants transfer.
        snapshot.iter().any(|p| {
            p.active()
                && p.info
                    .sources
                    .iter()
                    .any(|s| s.id == self.key.source && s.domains == self.key.domains)
        })
    }

    fn overlay(&self, original: &Sheet, path: &str) -> Option<Sheet> {
        if !cacheable(&self.bundle) {
            return None;
        }
        if self.bundle.sheet.bilingual() {
            return super::supplement::merge(original, &self.bundle.sheet);
        }
        self.bundle.translation.as_ref()?;
        let aligned = super::align(&self.bundle, path)?;
        super::supplement::merge(original, &aligned)
    }
}

fn lookup(
    t: &Track,
    track: Value,
    intent: Intent,
    notice: &mut String,
    on_fetch: impl FnOnce(),
) -> Option<Hit> {
    if !intent.current() {
        return None;
    }
    let mut ready = Some(on_fetch);
    let _lock = match REMOTE.try_lock() {
        Ok(lock) => lock,
        Err(std::sync::TryLockError::WouldBlock) => {
            // A previous track may still be waiting for a network timeout.
            if let Some(start) = ready.take() {
                start();
            }
            REMOTE.lock().ok()?
        }
        Err(_) => return None,
    };
    let query = Query {
        intent,
        path: &t.path,
        track,
        snapshot: plugins::current(),
    };
    if !query.current()
        || !query
            .snapshot
            .iter()
            .any(|p| p.active() && !p.info.sources.is_empty())
    {
        return None;
    }
    let path = lrc_file(&query.track);
    let name = path.file_name()?.to_str()?;
    let base = path.parent()?.parent()?;
    if let Intent::Supplement(_, original) = intent {
        let edited = path.with_extension("t.lrc");
        if edited.is_file() {
            let bundle = Bundle {
                sheet: original.clone(),
                translation: Some(edited_translation(t, &edited)?),
            };
            let sheet = super::align(&bundle, &t.path)?;
            return sheet
                .bilingual()
                .then(|| Hit::overlay(sheet, "手动译文".to_owned()));
        }
    }
    let db = if base.join("lyrics.sqlite").is_file() {
        Some(Cache::open(base).ok()?)
    } else {
        None
    };
    let entry = match db.as_ref() {
        Some(db) => db.current(name).ok()?,
        None => Entry::Missing,
    };
    let origin = match entry {
        Entry::Deleted if !matches!(intent, Intent::Manual(_)) => return None,
        Entry::Present(saved) => {
            match intent {
                Intent::Auto(_) if saved.active(&query.snapshot) && cacheable(&saved.bundle) => {
                    return Some(Hit {
                        bundle: editable(t, &query.track, saved.bundle),
                        label: format!("{} · 已缓存", saved.label),
                        cached: true,
                    });
                }
                Intent::Supplement(_, original) => {
                    let extra = db.as_ref()?.supplement(name).ok().flatten();
                    for candidate in extra.iter().chain(std::iter::once(&saved)) {
                        if candidate.active(&query.snapshot)
                            && let Some(sheet) = candidate.overlay(original, &t.path)
                            && query.current()
                        {
                            return Some(Hit::overlay(sheet, candidate.label.clone()));
                        }
                    }
                }
                _ => {}
            }
            Some(saved.key)
        }
        _ => None,
    };
    let (saved, merged) = query.fetch(base, origin.as_ref(), notice, ready)?;
    let mut db = match db {
        Some(db) => db,
        None => Cache::open(base).ok()?,
    };
    if !query.current() {
        return None;
    }
    let result = match intent {
        Intent::Manual(_) => replace_export(&path, &mut db, &saved),
        Intent::Supplement(..) if origin.is_some() => db.put_supplement(name, &saved),
        _ => db.put(name, &saved),
    };
    if let Err(err) = result {
        *notice = format!("缓存写入失败 · {err}");
        return None;
    }
    let bundle = if let Some(sheet) = merged {
        if origin.is_none() {
            let _ = export(&path, &saved.bundle.sheet);
        }
        Bundle {
            sheet,
            translation: None,
        }
    } else {
        editable(t, &query.track, saved.bundle)
    };
    Some(Hit {
        bundle,
        label: saved.label,
        cached: false,
    })
}

impl Hit {
    fn overlay(sheet: Sheet, label: String) -> Self {
        Self {
            bundle: Bundle {
                sheet,
                translation: None,
            },
            label,
            cached: true,
        }
    }
}

struct Query<'a> {
    intent: Intent<'a>,
    path: &'a str,
    track: Value,
    snapshot: std::sync::Arc<Vec<plugins::Plugin>>,
}

impl Query<'_> {
    fn current(&self) -> bool {
        self.intent.current() && std::sync::Arc::ptr_eq(&self.snapshot, &plugins::current())
    }

    fn fetch(
        &self,
        base: &Path,
        origin: Option<&SourceKey>,
        notice: &mut String,
        mut ready: Option<impl FnOnce()>,
    ) -> Option<(Saved, Option<Sheet>)> {
        let mut routes = providers(&self.snapshot);
        if matches!(self.intent, Intent::Auto(_)) && plugins::has(Kind::Translation) {
            // Never let alphabetical ordering hide a bilingual provider.
            routes.sort_by_key(|r| {
                (
                    !r.source.outputs.iter().any(|v| v == "translation"),
                    !r.source.can_supplement(),
                )
            });
        }
        let mut seen = std::collections::BTreeSet::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        for route in routes {
            let Some(worker) = route.plugin.info.javascript(&self.snapshot) else {
                continue;
            };
            let key = route.key();
            let operation = match self.intent {
                Intent::Supplement(..) if !route.source.can_supplement() => continue,
                Intent::Auto(_) | Intent::Supplement(..) if seen.insert(&route.source.domains) => {
                    "lyrics.fetch"
                }
                Intent::Manual(Action::Refresh)
                    if origin == Some(&key) && route.source.supports("lyrics.refresh") =>
                {
                    "lyrics.refresh"
                }
                Intent::Manual(Action::Choose(id)) if *id == route_id(&key) => "lyrics.fetch",
                _ => continue,
            };
            if !self.current() {
                return None;
            }
            let wait = base
                .join("limits")
                .join(format!("{:x}", Sha256::digest(key.domains.join("/"))))
                .join("cooldown.json");
            if cooldown(&wait) {
                *notice = "歌词来源暂时限流，请稍后再试".into();
                continue;
            }
            let plugin = route.plugin;
            let Ok(script) = plugin.script_text() else {
                continue;
            };
            let mut input = json!({"api":2,"protocol":2,"operation":operation,"sourceId":key.source,"track":self.track});
            if matches!(self.intent, Intent::Supplement(..)) {
                input["purpose"] = json!("translation");
            }
            let data = json!({"source":script,"grants":key.domains,"input":input});
            if let Some(start) = ready.take() {
                start();
            }
            let allowed = || {
                let granted = plugin.grants();
                self.current() && route.source.domains.iter().all(|d| granted.contains(d))
            };
            if !allowed() {
                return None;
            }
            let raw = worker.request(
                &["provider"],
                serde_json::to_vec(&data).ok()?,
                MAX,
                deadline.checked_duration_since(std::time::Instant::now())?,
            );
            if !allowed() {
                *notice = "插件或授权已变更，结果已丢弃".into();
                return None;
            }
            let Some(bundle) = response(&raw.unwrap_or_default(), &wait, notice) else {
                continue;
            };
            let saved = Saved {
                key,
                label: route.label(),
                version: plugin.info.version.clone(),
                fetched: now(),
                bundle,
            };
            let merged = if let Intent::Supplement(_, original) = self.intent {
                let Some(sheet) = saved.overlay(original, self.path) else {
                    continue;
                };
                if !allowed() {
                    return None;
                }
                Some(sheet)
            } else {
                None
            };
            return Some((saved, merged));
        }
        None
    }
}

// Deserialize potentially long word timelines directly. Only an unsuccessful
// reply requires interpreting a status code.
fn response(raw: &[u8], wait: &Path, notice: &mut String) -> Option<Bundle> {
    if let Ok(bundle) = serde_json::from_slice::<Bundle>(raw)
        && cacheable(&bundle)
    {
        return Some(bundle);
    }
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Status {
        retry_after: Option<u64>,
        missing: bool,
    }
    let status = serde_json::from_slice::<Status>(raw).unwrap_or_default();
    if let Some(retry) = status.retry_after {
        let _ = platform::save_json(&wait, &(now() + retry.clamp(60, 3600)));
        *notice = "歌词服务繁忙，请稍后再试".into();
    } else if status.missing {
        *notice = "没有找到可信的时间轴".into();
    } else {
        *notice = "在线歌词暂不可用，保留原歌词".into();
    }
    None
}
fn replace_export(path: &Path, db: &mut Cache, saved_record: &Saved) -> std::io::Result<()> {
    let dir = path.parent().unwrap();
    let staging = tempfile::tempdir_in(dir)?;
    let next = staging.path().join("new.lrc");
    export(&next, &saved_record.bundle.sheet)?;
    // Keep edits recoverable and publish only after the provider returns a valid sheet.
    let previous = dir.join("历史版本");
    fs::create_dir_all(&previous)?;
    let saved = tempfile::Builder::new()
        .prefix(&format!("{}-", path.file_stem().unwrap().to_string_lossy()))
        .suffix(".lrc")
        .tempfile_in(previous)?;
    fs::copy(path, saved.path())?;
    saved.keep()?;
    let old = staging.path().join("old.lrc");
    fs::rename(path, &old)?;
    if let Err(err) = fs::rename(&next, path)
        .and_then(|_| db.put(path.file_name().unwrap().to_str().unwrap(), saved_record))
    {
        fs::rename(old, path)?;
        return Err(err);
    }
    Ok(())
}
pub fn manage_cache(name: &str, track: Option<&Track>, action: Action) -> Result<(), String> {
    let dir = folder();
    if !list_files(&dir)
        .map_err(|e| e.to_string())?
        .iter()
        .any(|n| n == name)
    {
        return Err("缓存文件已变更，请刷新".into());
    }
    let path = dir.join(name);
    let matched = track.and_then(|t| Some((t, metadata(t)?)));
    if track.is_some() && matched.as_ref().is_none_or(|(_, m)| lrc_file(m) != path) {
        return Err("曲库已变更，请刷新".into());
    }
    if !matches!(action, Action::Delete) {
        let (t, meta) = matched.ok_or("找不到对应歌曲")?;
        let mut notice = String::from("请先安装并授权在线歌词插件");
        return lookup(t, meta, Intent::Manual(&action), &mut notice, || {})
            .map(|_| ())
            .ok_or(notice);
    }
    let _guard = REMOTE.lock().map_err(|_| "缓存忙")?;
    let delete = || -> std::io::Result<()> {
        let mut db = Cache::open(dir.parent().unwrap())?;
        let staging = tempfile::tempdir_in(&dir)?;
        let backup = staging.path().join("deleted");
        fs::rename(&path, &backup)?;
        if let Err(e) = db.delete(name) {
            if let Err(restore) = fs::rename(&backup, &path) {
                let _ = staging.keep();
                return Err(restore);
            }
            return Err(e);
        }
        Ok(())
    };
    delete().map_err(|e| e.to_string())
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
    fn refresh_keeps_manual_edits_and_separate_translation() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let path = dir.join("test.lrc");
        fs::write(&path, "old").unwrap();
        fs::write(dir.join("test.t.lrc"), "translation").unwrap();
        let mut bundle = Bundle::default();
        bundle.sheet.cues.push(Cue {
            text: "new".into(),
            ..Default::default()
        });
        let saved = Saved {
            key: SourceKey {
                plugin: "p".into(),
                source: "s".into(),
                domains: vec![],
            },
            label: "test".into(),
            version: "2.0.0".into(),
            fetched: 0,
            bundle,
        };
        let mut db = Cache::open(dir).unwrap();
        replace_export(&path, &mut db, &saved).unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        assert_eq!(db.origins().unwrap()[name].0, saved.key);
        assert!(matches!(db.current(name).unwrap(), Entry::Present(_)));
        db.put_supplement(name, &saved).unwrap();
        assert_eq!(db.supplement(name).unwrap().unwrap().key, saved.key);
        db.put(name, &saved).unwrap();
        assert!(db.supplement(name).unwrap().is_none());
        db.put_supplement(name, &saved).unwrap();
        db.delete(name).unwrap();
        assert!(matches!(db.current(name).unwrap(), Entry::Deleted));
        assert!(db.supplement(name).unwrap().is_none());
        assert!(fs::read_to_string(path).unwrap().contains("new"));
        assert_eq!(
            fs::read_to_string(dir.join("test.t.lrc")).unwrap(),
            "translation"
        );
        let old = fs::read_dir(dir.join("历史版本"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(fs::read_to_string(old.path()).unwrap(), "old");
    }
    #[test]
    fn missing_is_retryable_but_rate_limit_persists() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("cooldown.json");
        let mut status = String::new();
        assert!(response(br#"{"missing":true}"#, &marker, &mut status).is_none());
        assert!(status.contains("可信") && !marker.exists());
        assert!(response(br#"{"retry_after":20}"#, &marker, &mut status).is_none());
        assert!(status.contains("繁忙") && cooldown(&marker));
        assert!(read::<u64>(&marker).unwrap() >= now() + 58);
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
