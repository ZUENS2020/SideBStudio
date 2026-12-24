//! User actions are independent of both provider installation and file existence.
use super::*;
use std::{io, path::Path};

#[derive(Default)]
pub struct SongState {
    pub paused: bool,
    pub cached: bool,
    pub available: bool,
    pub fetch: bool,
    pub supplement: bool,
}

fn identity(t: &Track) -> Result<(String, Value), String> {
    let meta = metadata(t).ok_or("缺少用于匹配的歌曲信息")?;
    let name = lrc_file(&meta)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    Ok((name, meta))
}

pub fn song_state(t: &Track) -> Result<SongState, String> {
    let Ok((name, _)) = identity(t) else {
        return Ok(SongState::default());
    };
    let base = platform::home().join("LyricCache");
    let (paused, cached) = if base.join("lyrics.sqlite").is_file() {
        Cache::open(&base)
            .and_then(|db| db.state(&name))
            .map_err(|e| e.to_string())?
    } else {
        (false, false)
    };
    let snapshot = plugins::current();
    let sources = providers(&snapshot);
    let available = !t.offline && !t.path.starts_with(crate::provider::PREFIX);
    let fetch = available && !sources.is_empty();
    let supplement = fetch
        && plugins::has(Kind::Translation)
        && sources.iter().any(|route| route.source.can_supplement())
        && !super::super::has_translation_file(Path::new(&t.path));
    Ok(SongState {
        paused,
        cached,
        available,
        fetch,
        supplement,
    })
}

pub fn resume_all() -> Result<usize, String> {
    let _lock = COMMIT.lock().map_err(|_| "缓存忙")?;
    Cache::open(folder().parent().unwrap())
        .and_then(|db| db.resume_all())
        .map_err(|e| e.to_string())
}

/// Capture the generation on the UI thread, before the worker can be delayed
/// by a track or plugin change. Local preference edits still apply to their row.
pub fn manage_cache(
    name: Option<&str>,
    track: Option<&Track>,
    action: Action,
    token: u64,
) -> Result<(), String> {
    let matched = track.map(identity).transpose()?;
    let name = name
        .or_else(|| matched.as_ref().map(|(k, _)| k.as_str()))
        .ok_or("找不到对应歌曲")?;
    if Path::new(name).file_name().and_then(|s| s.to_str()) != Some(name)
        || name.contains(['/', '\\', ':'])
        || !name.to_ascii_lowercase().ends_with(".lrc")
    {
        return Err("缓存条目无效".into());
    }
    if matched.as_ref().is_some_and(|(key, _)| key != name) {
        return Err("曲库已变更，请刷新".into());
    }
    if matches!(action, Action::Fetch | Action::Refresh | Action::Choose(_)) {
        let t = track.ok_or("找不到对应歌曲")?;
        if t.offline || t.path.starts_with(crate::provider::PREFIX) {
            return Err("此曲目暂不支持在线匹配".into());
        }
        if !is_current_request(token) {
            return Err("歌曲或插件已变更，已取消匹配".into());
        }
        let (_, meta) = matched.ok_or("找不到对应歌曲")?;
        let mut notice = String::from("请先安装并授权在线歌词插件");
        return lookup(
            t,
            meta,
            Intent::Manual(&action),
            &mut Attempt::manual(token),
            &mut notice,
            || {},
        )
        .map(|_| ())
        .ok_or(notice);
    }
    let mut active = COMMIT.lock().map_err(|_| "缓存忙")?;
    let dir = folder();
    let mut db = Cache::open(dir.parent().unwrap()).map_err(|e| e.to_string())?;
    if active.as_deref() == Some(name) {
        *active = None;
    }
    match action {
        Action::Pause => db.set_paused(name, true),
        Action::Resume => db.set_paused(name, false),
        Action::Clear => clear_export(&dir.join(name), name, &mut db),
        _ => unreachable!(),
    }
    .map_err(|e| e.to_string())
}

// A matching name alone never proves that a file is still the generated export.
pub(super) fn generated(path: &Path, sheet: &Sheet) -> io::Result<bool> {
    let info = path.symlink_metadata()?;
    if !info.is_file() || info.len() > MAX as u64 {
        return Ok(false);
    }
    let mut expected = Vec::new();
    write_sheet(&mut expected, sheet)?;
    Ok(info.len() == expected.len() as u64 && fs::read(path)? == expected)
}

pub(super) fn clear_export(path: &Path, name: &str, db: &mut Cache) -> io::Result<()> {
    let Some(saved) = db.current(name)? else {
        return db.clear(name);
    };
    if !path.try_exists()? || !generated(path, &saved.bundle.sheet)? {
        return db.clear(name);
    }
    let staging = tempfile::tempdir_in(path.parent().unwrap())?;
    let old = staging.path().join("original");
    fs::rename(path, &old)?;
    let result = generated(&old, &saved.bundle.sheet).and_then(|same| {
        if !same {
            return Err(io::Error::other("文件已变更，取消清理"));
        }
        db.clear(name)
    });
    if let Err(err) = result {
        // Keep the staged copy if an editor recreated the path during the operation.
        if path.exists() || fs::rename(&old, path).is_err() {
            let saved = staging.keep();
            return Err(io::Error::other(format!(
                "原文件保存在 {}",
                saved.display()
            )));
        }
        return Err(err);
    }
    Ok(())
}

pub(super) fn replace_export(path: &Path, db: &mut Cache, saved: &Saved) -> io::Result<()> {
    let dir = path.parent().unwrap();
    let name = path.file_name().unwrap().to_str().unwrap();
    fs::create_dir_all(dir)?;
    let mut next = tempfile::NamedTempFile::new_in(dir)?;
    write_sheet(&mut next, &saved.bundle.sheet)?;
    let previous = if path.try_exists()? {
        let Some(previous) = db.current(name)? else {
            return Err(io::Error::other("已保留同名的本地歌词文件"));
        };
        if !generated(path, &previous.bundle.sheet)? {
            return Err(io::Error::other("歌词文件已编辑，已保留当前版本"));
        }
        // Move the previous version into history before installing the validated file.
        // It serves as a rollback copy even if another editor takes the original path.
        let history = dir.join("历史版本");
        fs::create_dir_all(&history)?;
        let backup = tempfile::Builder::new()
            .prefix(&format!("{}-", path.file_stem().unwrap().to_string_lossy()))
            .suffix(".lrc")
            .tempfile_in(history)?
            .into_temp_path()
            .keep()
            .map_err(|e| e.error)?;
        if let Err(e) = fs::rename(path, &backup) {
            let _ = fs::remove_file(backup);
            return Err(e);
        }
        Some((backup, previous.bundle.sheet))
    } else {
        None
    };
    let mut installed = false;
    let result = (|| {
        if let Some((old, sheet)) = &previous
            && !generated(old, sheet)?
        {
            return Err(io::Error::other("歌词文件已变更，取消替换"));
        }
        next.persist_noclobber(path).map_err(|e| e.error)?;
        installed = true;
        db.put(name, saved)
    })();
    if let Err(err) = result {
        if installed && generated(path, &saved.bundle.sheet).unwrap_or(false) {
            let _ = fs::remove_file(path);
        }
        if let Some((old, _)) = previous
            && (path.exists() || fs::rename(&old, path).is_err())
        {
            return Err(io::Error::other(format!("原文件保存在 {}", old.display())));
        }
        return Err(err);
    }
    Ok(())
}
