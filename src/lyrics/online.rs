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
// Short disk operations only. Do not hold this while awaiting a provider.
static COMMIT: Mutex<Option<String>> = Mutex::new(None);
pub fn invalidate() -> u64 {
    GENERATION.fetch_add(1, Ordering::AcqRel).wrapping_add(1)
}
pub fn is_current_request(token: u64) -> bool {
    current_request() == token
}
pub fn current_request() -> u64 {
    GENERATION.load(Ordering::Acquire)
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
fn write_sheet(mut output: impl std::io::Write, sheet: &Sheet) -> std::io::Result<()> {
    for cue in sheet
        .cues
        .iter()
        .filter(|c| !c.dots && !c.text.trim().is_empty())
    {
        let ms = (cue.start * 1000.).round() as u64;
        writeln!(
            output,
            "[{:02}:{:02}.{:03}]{}",
            ms / 60000,
            ms / 1000 % 60,
            ms % 1000,
            cue.text.replace(['\r', '\n'], " ")
        )?;
    }
    Ok(())
}
fn export(path: &Path, sheet: &Sheet) -> std::io::Result<()> {
    if path.try_exists()? {
        return Ok(());
    }
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    write_sheet(&mut temp, sheet)?;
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
    pub managed: bool,
    pub legacy: bool,
}
impl CacheEntry {
    pub fn title(&self) -> &str {
        if (self.managed || self.index.is_some() || self.legacy)
            && let Some((title, hash)) = self
                .name
                .strip_suffix("].lrc")
                .and_then(|s| s.rsplit_once(" ["))
            && hash.len() == 10
            && hash.bytes().all(|c| c.is_ascii_hexdigit())
        {
            return title;
        }
        &self.name
    }
}
pub struct CachePage {
    pub sources: Vec<CacheSource>,
    pub rows: Vec<CacheEntry>,
    pub paused: Vec<CacheEntry>,
}

#[path = "cache.rs"]
mod cache;
use cache::Cache;
#[path = "cache_actions.rs"]
mod actions;
use actions::replace_export;
pub use actions::{manage_cache, resume_all, song_state};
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
    let db = Cache::open(dir.parent().unwrap())?;
    let paused = db
        .pauses()?
        .into_iter()
        .map(|(name, legacy)| CacheEntry {
            index: known.get(&dir.join(&name)).copied(),
            name,
            legacy,
            retry: false,
            managed: false,
            origin: if legacy {
                "旧版已删除"
            } else {
                "已暂停自动匹配"
            }
            .into(),
        })
        .collect();
    let mut origins = db.origins()?;
    let mut names = list_files(&dir)?;
    names.extend(origins.keys().cloned());
    names.sort_by_cached_key(|s| s.to_lowercase());
    names.dedup();
    let rows = names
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
            let managed = saved.is_some();
            let origin = saved
                .map(|s| s.1)
                .unwrap_or_else(|| "本地文件 · 已保留".into());
            CacheEntry {
                name,
                index,
                origin,
                retry,
                managed,
                legacy: false,
            }
        })
        .collect();
    Ok(CachePage {
        sources,
        rows,
        paused,
    })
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
fn cacheable(bundle: &Bundle) -> bool {
    !bundle.sheet.plain
        && !bundle.sheet.cues.is_empty()
        && bundle.sheet.valid()
        && bundle.translation.as_ref().is_none_or(Sheet::valid)
}
pub enum Action {
    Clear,
    Pause,
    Resume,
    Fetch,
    Refresh,
    Choose(String),
}

#[derive(Clone, Copy)]
enum Intent<'a> {
    Auto,
    Supplement(&'a Sheet),
    Manual(&'a Action),
}

/// A primary fetch and a translation share the same budget and domain set.
pub(super) struct Attempt {
    token: u64,
    pub network: bool,
    explicit: bool,
    deadline: Option<std::time::Instant>,
    tried: std::collections::BTreeSet<Vec<String>>,
}
impl Attempt {
    pub fn new(token: u64, network: bool) -> Self {
        Self {
            token,
            network,
            explicit: false,
            deadline: None,
            tried: Default::default(),
        }
    }
    fn manual(token: u64) -> Self {
        Self {
            explicit: true,
            ..Self::new(token, true)
        }
    }
}

pub(super) struct Hit {
    pub bundle: Bundle,
    pub label: String,
}

pub(super) fn get(t: &Track, attempt: &mut Attempt, notice: &mut String) -> Option<Hit> {
    lookup(t, metadata(t)?, Intent::Auto, attempt, notice, || {})
}

pub(super) fn supplement(
    t: &Track,
    attempt: &mut Attempt,
    original: &Sheet,
    notice: &mut String,
    on_fetch: impl FnOnce(),
) -> Option<(Sheet, String)> {
    let hit = lookup(
        t,
        metadata(t)?,
        Intent::Supplement(original),
        attempt,
        notice,
        on_fetch,
    )?;
    Some((hit.bundle.sheet, hit.label))
}

pub fn translate_song(t: &Track, original: &Sheet, token: u64) -> Result<(Sheet, String), String> {
    if t.offline
        || t.path.starts_with(crate::provider::PREFIX)
        || original.plain
        || original.cues.is_empty()
        || original.bilingual()
        || super::has_translation_file(Path::new(&t.path))
    {
        return Err("保留已有歌词和译文".into());
    }
    if !plugins::has(Kind::Translation) {
        return Err("请先启用双语译文插件".into());
    }
    let mut notice = "未启用可补译的歌词来源".to_owned();
    supplement(t, &mut Attempt::manual(token), original, &mut notice, || {}).ok_or(notice)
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
    attempt: &mut Attempt,
    notice: &mut String,
    on_fetch: impl FnOnce(),
) -> Option<Hit> {
    if !is_current_request(attempt.token) {
        return None;
    }
    let query = Query {
        intent,
        token: attempt.token,
        path: &t.path,
        track,
        snapshot: plugins::current(),
    };
    if !query.current() {
        return None;
    }
    let path = lrc_file(&query.track);
    let name = path.file_name()?.to_str()?;
    let base = path.parent()?.parent()?;
    if let Intent::Supplement(original) = intent {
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
        None => None,
    };
    if matches!(intent, Intent::Auto)
        && path.is_file()
        && entry
            .as_ref()
            .is_none_or(|s| !actions::generated(&path, &s.bundle.sheet).unwrap_or(false))
        && let Some(local) = super::source(&t.path, path.to_str(), &Default::default())
        && !local.sheet.plain
    {
        return Some(Hit {
            bundle: editable(t, &query.track, local),
            label: "本地编辑".into(),
        });
    }
    let origin = match entry {
        Some(saved) => {
            match intent {
                Intent::Auto if saved.active(&query.snapshot) && cacheable(&saved.bundle) => {
                    if attempt.network && !path.exists() {
                        let _commit = COMMIT.lock().ok()?;
                        // A concurrent clear may have removed this record since we read it.
                        if query.current() && db.as_ref()?.state(name).ok()?.1 {
                            let _ = export(&path, &saved.bundle.sheet);
                        }
                    }
                    return Some(Hit {
                        bundle: editable(t, &query.track, saved.bundle),
                        label: format!("{} · 已缓存", saved.label),
                    });
                }
                Intent::Supplement(original) => {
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
        None => None,
    };
    if !attempt.explicit
        && let Some(db) = &db
        && db.paused(name).ok()?
    {
        *notice = "已暂停此曲自动匹配".into();
        return None;
    }
    if !attempt.network || !query.current() {
        return None;
    }
    // Only serialize actual provider calls. A slow previous song must never
    // block cached lyrics, local translations or reading the pause setting.
    let mut ready = Some(on_fetch);
    let _remote = match REMOTE.try_lock() {
        Ok(lock) => lock,
        Err(std::sync::TryLockError::WouldBlock) => {
            if let Some(start) = ready.take() {
                start();
            }
            REMOTE.lock().ok()?
        }
        Err(_) => return None,
    };
    {
        let mut active = COMMIT.lock().ok()?;
        if !query.current() {
            return None;
        }
        *active = Some(name.to_owned());
    }
    let (saved, merged) = query.fetch(base, origin.as_ref(), attempt, notice, ready)?;
    let active = COMMIT.lock().ok()?;
    if active.as_deref() != Some(name) || !query.current() || !query.granted(&saved.key) {
        *notice = "歌曲、插件或授权已变更，结果已丢弃".into();
        return None;
    }
    let mut db = match db {
        Some(db) => db,
        None => Cache::open(base).ok()?,
    };
    if !query.current() {
        return None;
    }
    let result = match intent {
        Intent::Manual(..) => replace_export(&path, &mut db, &saved),
        Intent::Supplement(..) if origin.is_some() => db.put_supplement(name, &saved),
        _ => db.put(name, &saved),
    };
    if let Err(err) = result {
        *notice = format!("缓存写入失败 · {err}");
        return None;
    }
    if !matches!(intent, Intent::Manual(_)) && (merged.is_none() || origin.is_none()) {
        let _ = export(&path, &saved.bundle.sheet);
    }
    drop(active);
    let bundle = if let Some(sheet) = merged {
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
        }
    }
}

struct Query<'a> {
    intent: Intent<'a>,
    token: u64,
    path: &'a str,
    track: Value,
    snapshot: std::sync::Arc<Vec<plugins::Plugin>>,
}

impl Query<'_> {
    fn current(&self) -> bool {
        is_current_request(self.token)
            && std::sync::Arc::ptr_eq(&self.snapshot, &plugins::current())
    }

    fn granted(&self, key: &SourceKey) -> bool {
        self.snapshot
            .iter()
            .find(|p| p.info.id == key.plugin)
            .is_some_and(|p| {
                let grants = p.grants();
                key.domains.iter().all(|d| grants.contains(d))
            })
    }
    fn fetch(
        &self,
        base: &Path,
        origin: Option<&SourceKey>,
        attempt: &mut Attempt,
        notice: &mut String,
        mut ready: Option<impl FnOnce()>,
    ) -> Option<(Saved, Option<Sheet>)> {
        let mut routes = providers(&self.snapshot);
        if matches!(self.intent, Intent::Auto | Intent::Manual(Action::Fetch))
            && plugins::has(Kind::Translation)
        {
            // Never let alphabetical ordering hide a bilingual provider.
            routes.sort_by_key(|r| {
                (
                    !r.source.outputs.iter().any(|v| v == "translation"),
                    !r.source.can_supplement(),
                )
            });
        }
        if routes.is_empty()
            && (!matches!(self.intent, Intent::Supplement(..)) || attempt.explicit)
            && self
                .snapshot
                .iter()
                .any(|p| p.active() && !p.info.sources.is_empty())
        {
            *notice = "请在插件设置中授权歌词来源".into();
        }
        let deadline = *attempt
            .deadline
            .get_or_insert_with(|| std::time::Instant::now() + Duration::from_secs(10));
        // A later provider's empty result must not hide a temporary rate limit.
        let mut limited = None;
        for route in routes {
            let Some(worker) = route.plugin.info.javascript(&self.snapshot) else {
                continue;
            };
            let key = route.key();
            let operation = match self.intent {
                Intent::Supplement(..) if !route.source.can_supplement() => continue,
                Intent::Auto | Intent::Supplement(..) | Intent::Manual(Action::Fetch)
                    if attempt.tried.insert(route.source.domains.clone()) =>
                {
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
            if !self.current() || COMMIT.lock().ok()?.is_none() {
                return None;
            }
            let wait = base
                .join("limits")
                .join(format!("{:x}", Sha256::digest(key.domains.join("/"))))
                .join("cooldown.json");
            if cooldown(&wait) {
                limited = Some(status::waiting(&wait));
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
                self.current()
                    && self.granted(&key)
                    && COMMIT.lock().is_ok_and(|active| active.is_some())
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
            let Ok(raw) = raw else {
                *notice = "歌词请求超时或插件不可用".into();
                continue;
            };
            let Some(bundle) = response(&raw, &wait, notice) else {
                if cooldown(&wait) {
                    limited = Some(notice.clone());
                }
                continue;
            };
            let saved = Saved {
                key,
                label: route.label(),
                version: plugin.info.version.clone(),
                fetched: now(),
                bundle,
            };
            let merged = if let Intent::Supplement(original) = self.intent {
                let Some(sheet) = saved.overlay(original, self.path) else {
                    *notice = "暂无与原文时间轴一致的译文".into();
                    continue;
                };
                Some(sheet)
            } else {
                None
            };
            return Some((saved, merged));
        }
        if let Some(wait) = limited {
            *notice = wait;
        }
        None
    }
}

#[path = "provider_status.rs"]
mod status;
use status::{cooldown, response};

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
        // An existing file without a proven origin is never overwritten.
        assert!(replace_export(&path, &mut db, &saved).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
        fs::remove_file(&path).unwrap();
        let mut saved = saved;
        saved.bundle.sheet.cues[0].text = "old".into();
        replace_export(&path, &mut db, &saved).unwrap();
        saved.bundle.sheet.cues[0].text = "new".into();
        replace_export(&path, &mut db, &saved).unwrap();
        let name = path.file_name().unwrap().to_str().unwrap();
        assert_eq!(db.origins().unwrap()[name].0, saved.key);
        assert!(db.current(name).unwrap().is_some());
        db.put_supplement(name, &saved).unwrap();
        assert_eq!(db.supplement(name).unwrap().unwrap().key, saved.key);
        db.put(name, &saved).unwrap();
        assert!(db.supplement(name).unwrap().is_none());
        db.put_supplement(name, &saved).unwrap();
        db.set_paused(name, true).unwrap();
        fs::write(&path, "手动修改").unwrap();
        assert!(replace_export(&path, &mut db, &saved).is_err());
        actions::clear_export(&path, name, &mut db).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "手动修改");
        assert!(db.paused(name).unwrap());
        db.set_paused(name, false).unwrap();
        assert!(db.current(name).unwrap().is_none());
        assert!(!db.paused(name).unwrap());
        assert!(db.supplement(name).unwrap().is_none());
        fs::remove_file(&path).unwrap();
        // Simulate an SQLite write failure after the replacement was staged.
        saved.fetched = u64::MAX;
        assert!(replace_export(&path, &mut db, &saved).is_err());
        assert!(!path.exists());
        assert!(db.current(name).unwrap().is_none());
        saved.fetched = 1;
        replace_export(&path, &mut db, &saved).unwrap();
        saved.fetched = u64::MAX;
        saved.bundle.sheet.cues[0].text = "failed".into();
        assert!(replace_export(&path, &mut db, &saved).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "[00:00.000]new\n");
        assert_eq!(db.current(name).unwrap().unwrap().fetched, 1);
        actions::clear_export(&path, name, &mut db).unwrap();
        assert!(!path.exists());
        assert_eq!(
            fs::read_to_string(dir.join("test.t.lrc")).unwrap(),
            "translation"
        );
        let old = fs::read_dir(dir.join("历史版本"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        assert_eq!(fs::read_to_string(old.path()).unwrap(), "[00:00.000]old\n");
    }
    #[test]
    fn missing_is_retryable_but_rate_limit_persists() {
        let dir = tempfile::tempdir().unwrap();
        let marker = dir.path().join("cooldown.json");
        let mut status = String::new();
        assert!(response(br#"{"missing":true}"#, &marker, &mut status).is_none());
        assert!(status.contains("可信") && !marker.exists());
        assert!(response(br#"{"retry_after":20}"#, &marker, &mut status).is_none());
        assert!(status.contains("频繁") && cooldown(&marker));
        assert!(status::remaining(&marker, now()) >= 18);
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
