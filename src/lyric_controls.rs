//! Song menu and cache page share the same background actions.
use super::{APP, App, CachedLyric, Studio, library_tasks, listen, sync};
use side_b::{
    lyrics::{self, CacheAction},
    platform,
};
use slint::ComponentHandle;

pub fn open(u: &Studio, a: &mut App) {
    let Some(id) = a.d.current_or_preview() else {
        return;
    };
    let t = a.d.tracks[id].clone();
    u.set_lyric_tool_ready(false);
    u.set_confirm_clear(false);
    u.set_lyric_tools(true);
    u.set_can_supplement(false);
    u.set_can_fetch_lyrics(false);
    let w = u.as_weak();
    std::thread::spawn(move || {
        let state = lyrics::song_state(&t);
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                if !u.get_lyric_tools() || a.d.current_or_preview() != Some(id) {
                    return;
                }
                match state {
                    Ok(state) => {
                        u.set_song_paused(state.paused);
                        u.set_song_cached(state.cached);
                        u.set_can_pause_lyrics(state.available || state.paused);
                        u.set_can_fetch_lyrics(state.fetch);
                        u.set_can_supplement(
                            state.supplement
                                && !u.get_attached()
                                && !a.d.sheet.plain
                                && !a.d.sheet.cues.is_empty()
                                && !a.d.sheet.bilingual(),
                        );
                        u.set_lyric_tool_ready(true);
                    }
                    Err(e) => {
                        u.set_lyric_tools(false);
                        a.d.error = e;
                        sync(&u, a);
                    }
                }
            })
        });
    });
}

pub fn resume_all(u: &Studio) {
    if u.get_cache_loading() {
        return;
    }
    u.set_confirm_resume(false);
    u.set_cache_loading(true);
    let w = u.as_weak();
    std::thread::spawn(move || {
        let result = lyrics::resume_all();
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                u.set_cache_loading(false);
                if let Err(e) = result {
                    a.d.error = e;
                    sync(&u, a);
                }
                // A bulk change never starts a playback lookup.
                library_tasks::load_lyric_cache(&u, a);
            })
        });
    });
}

pub fn change(u: &Studio, a: &mut App, row: Option<CachedLyric>, action: CacheAction) {
    if u.get_cache_loading() {
        return;
    }
    let id = match &row {
        Some(r) => usize::try_from(r.index).ok(),
        None => a.d.current_or_preview(),
    };
    let track = id.and_then(|i| a.d.tracks.get(i)).cloned();
    if (id.is_some() || row.is_none()) && track.is_none() {
        a.d.error = "曲库已变更，请刷新".into();
        return;
    }
    let current = id.is_some() && id == a.d.current_or_preview();
    let clear = matches!(action, CacheAction::Clear);
    let resume = matches!(action, CacheAction::Resume);
    if let Some(row) = &row
        && !matches!(action, CacheAction::Pause | CacheAction::Resume)
        && !a.d.s.lyric_files.is_empty()
    {
        let path = lyrics::cache_directory().join(row.name.as_str());
        let key = platform::key(&path.to_string_lossy());
        if a.d.s.lyric_files.values().any(|f| platform::key(f) == key) {
            a.d.error = "此歌词文件已手动绑定，请先解除绑定".into();
            u.set_deleting_cache("".into());
            sync(u, a);
            return;
        }
    }
    let token = current.then(|| {
        a.d.lyric_online = true;
        u.set_matching(false);
        lyrics::invalidate()
    });
    u.set_deleting_cache("".into());
    u.set_confirm_resume(false);
    u.set_cache_loading(true);
    let w = u.as_weak();
    let generation = token.unwrap_or_else(lyrics::current_request);
    std::thread::spawn(move || {
        let name = row.as_ref().map(|r| r.name.as_str());
        let result = lyrics::manage_cache(name, track.as_ref(), action, generation);
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                u.set_cache_loading(false);
                let still_current =
                    id == a.d.current_or_preview() && token.is_some_and(lyrics::is_current_request);
                if let Err(e) = result {
                    if still_current {
                        a.d.lyric_note.clone_from(&e);
                        u.set_sheet_note(e.as_str().into());
                    }
                    a.d.error = e;
                } else if still_current {
                    if clear {
                        a.d.lyrics_cleared = id;
                    }
                    if resume {
                        a.d.lyrics_cleared = None;
                        listen::read_sheet(&u, &mut a.d, id);
                    } else {
                        listen::reload_cache(&u, &mut a.d, id);
                    }
                }
                if u.get_browser() == 17 {
                    library_tasks::load_lyric_cache(&u, a);
                }
                sync(&u, a);
            })
        });
    });
}

pub fn supplement(u: &Studio, a: &mut App) {
    let Some(id) = a.d.current_or_preview() else {
        return;
    };
    if !u.get_can_supplement() || u.get_cache_loading() {
        return;
    }
    let track = a.d.tracks[id].clone();
    let original = a.d.sheet.clone();
    let token = lyrics::invalidate();
    a.d.lyric_online = true;
    u.set_matching(true);
    u.set_cache_loading(true);
    let w = u.as_weak();
    std::thread::spawn(move || {
        let result = lyrics::translate_song(&track, &original, token);
        let _ = w.upgrade_in_event_loop(move |u| {
            APP.with_borrow_mut(|a| {
                u.set_cache_loading(false);
                if u.get_browser() == 17 {
                    library_tasks::load_lyric_cache(&u, a);
                }
                if !lyrics::is_current_request(token) || a.d.current_or_preview() != Some(id) {
                    return;
                }
                u.set_matching(false);
                match result {
                    Ok((sheet, label)) => {
                        a.d.sheet = sheet;
                        a.d.revision = a.d.revision.wrapping_add(1);
                        a.d.lyric_note = format!("译文来自{label}");
                    }
                    Err(e) => {
                        a.d.error.clone_from(&e);
                        a.d.lyric_note = e;
                    }
                }
                u.set_sheet_note(a.d.lyric_note.as_str().into());
                sync(&u, a);
            })
        });
    });
}
