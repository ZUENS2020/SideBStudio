//! Offline shell check. No audio output or provider requests.
use super::*;

pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    assert!(u.get_can_read());
    assert!(plugins::current().iter().all(|p| p.info.sources.is_empty()));
    let current = APP.with_borrow_mut(|a| {
        assert!(a.d.tracks.len() >= 6);
        let ids = (0..6).collect();
        a.d.replace_queue(ids, 2);
        a.d.s.pos = 18.;
        a.d.current().unwrap()
    });
    dispatch(u, "panel", 0);
    dispatch(u, "set-mode", 2);
    APP.with_borrow(|a| {
        assert_eq!(a.d.current(), Some(current));
        assert_eq!(a.d.s.pos, 18.);
        assert_eq!(a.d.s.cursor, 0);
        let visible: Vec<_> = u
            .get_upcoming()
            .iter()
            .map(|row| row.index as usize)
            .collect();
        assert_eq!(visible, a.d.s.queue);
    });
    after(u, 400, |u| {
        shot(u, "shuffled");
        dispatch(u, "close-queue", 0);
        dispatch(u, "set-mode", 3);
        dispatch(u, "listen", 0);
        until(
            u,
            120,
            |u| u.get_page() == 2 && !u.get_matching(),
            |u| {
                u.set_song_menu(true);
                dispatch(u, "song-lyrics", 0);
                until(
                    u,
                    120,
                    |u| u.get_lyric_tool_ready(),
                    |u| {
                        assert!(!u.get_song_paused());
                        after(u, 520, |u| {
                            shot(u, "song-lyrics");
                            u.set_song_menu(false);
                            dispatch(u, "pause-song-lyrics", 0);
                            until(u, 100, |u| !u.get_cache_loading(), try_cache);
                        });
                    },
                );
            },
        );
    });
}
fn try_cache(u: &Studio) {
    dispatch(u, "listen", 0);
    dispatch(u, "nav", 9);
    until(
        u,
        120,
        |u| !u.get_cache_loading(),
        |u| {
            let paused = u.get_paused_names().row_count();
            assert!(paused > 0);
            after(u, 400, move |u| {
                shot(u, "files");
                u.set_paused_filter(true);
                after(u, 220, move |u| {
                    shot(u, "paused");
                    assert_eq!(u.get_cache_rows().row_count(), paused);
                    let id = u
                        .get_cache_rows()
                        .iter()
                        .position(|r| r.index == 2)
                        .unwrap();
                    dispatch(u, "resume-lyric-cache", id as i32);
                    until(
                        u,
                        100,
                        |u| !u.get_cache_loading(),
                        move |u| {
                            assert_eq!(u.get_paused_names().row_count(), paused - 1);
                            dispatch(u, "resume-all-lyrics", 0);
                            until(
                                u,
                                100,
                                |u| !u.get_cache_loading(),
                                |u| {
                                    assert_eq!(u.get_paused_names().row_count(), 0);
                                    complete();
                                },
                            );
                        },
                    );
                });
            });
        },
    );
}
