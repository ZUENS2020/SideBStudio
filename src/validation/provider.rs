//! Only a disposable mock provider may drive this probe. No account mutation.
use super::*;
fn command(u: &Studio, op: &str, index: i32) {
    u.invoke_source_command(op.into(), index, "".into())
}
fn page_ready(u: &Studio) -> bool {
    !u.get_source_busy() && u.get_source_items().row_count() == 15
}
fn audio_ready(id: &str) -> bool {
    APP.with_borrow(|a| {
        a.d.audio.is_some()
            && a.d.playback_time() > 0.12
            && a.d
                .current()
                .is_some_and(|i| a.d.tracks[i].path.ends_with(id))
    })
}
pub(super) fn run(u: &Studio) {
    assert!(home().join("mock-test.flag").is_file());
    if home().join("remote.sbp").is_file() {
        let store = plugins::Store::local();
        let m = store.install(&home().join("remote.sbp")).unwrap();
        assert_eq!(m.id, "mock-music");
        store.enable(&m.id, true).unwrap();
        assert!(home().join("public-audio-test.flag").is_file());
        for host in ["example.org", "mdn.github.io"] {
            store.permit(&m.id, host, true).unwrap();
        }
        until(
            u,
            140,
            |_| side_b::provider::active("mock-music").is_some(),
            connect,
        );
    } else {
        connect(u)
    }
}
fn connect(u: &Studio) {
    sources::open(u, "mock-music");
    assert_eq!(u.get_source_items().row_count(), 1);
    command(u, "select", 0);
    until(u, 200, page_ready, |u| {
        assert_eq!(u.get_source_quality(), "自动");
        command(u, "quality", 0);
        until(
            u,
            200,
            |u| u.get_source_quality() == "原始",
            select_playlist,
        );
    });
}
fn select_playlist(u: &Studio) {
    assert!(u.get_source_links().row_count() >= 5);
    let playlist = u
        .get_source_links()
        .iter()
        .position(|row| !row.section && row.icon == "list")
        .unwrap();
    command(u, "sidebar", playlist as i32);
    until(u, 200, page_ready, |u| {
        shot(u, "sidebar");
        command(u, "next", 0);
        until(u, 200, page_ready, start_second_page);
    });
}
fn start_second_page(u: &Studio) {
    assert_eq!(u.get_source_offset(), 15);
    command(u, "select", 0);
    until(
        u,
        600,
        |_| audio_ready("/16"),
        |u| {
            shot(u, "playing");
            dispatch(u, "next", -1);
            until(u, 600, |_| audio_ready("/15"), reverse);
        },
    )
}
fn reverse(u: &Studio) {
    shot(u, "previous");
    dispatch(u, "next", 1);
    until(
        u,
        600,
        |_| audio_ready("/16"),
        |u| {
            command(u, "next", 0);
            until(
                u,
                200,
                |u| !u.get_source_busy() && u.get_source_items().row_count() == 3,
                finish_page,
            );
        },
    );
}
fn finish_page(u: &Studio) {
    assert!(audio_ready("/16"));
    command(u, "select", 2);
    until(
        u,
        600,
        |_| audio_ready("/33"),
        |u| {
            assert!(APP.with_borrow(|a| a.d.tracks.is_empty()));
            shot(u, "end");
            complete()
        },
    )
}

// Verify a real native decoder and a live unload without touching the user's data.
pub(super) fn directory(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    let store = plugins::Store::local();
    let info = store.install(&home().join("folder.sbp")).unwrap();
    assert_eq!(info.id, "folder-mount");
    store.enable(&info.id, true).unwrap();
    until(
        u,
        140,
        |_| side_b::provider::active("folder-mount").is_some(),
        |u| {
            let mut s = side_b::provider::Session::new("folder-mount").unwrap();
            let profile = s.attach_directory(&home().join("fixture")).unwrap();
            let mount = s.mount(&profile).unwrap();
            assert!(
                side_b::provider::session(&mount)
                    .unwrap()
                    .call("delete", "root", serde_json::Value::Null, 0)
                    .is_err()
            );
            sources::refresh_sidebar(u);
            until(
                u,
                100,
                |u| u.get_source_links().row_count() == 2,
                |u| {
                    command(u, "sidebar", 1);
                    until(
                        u,
                        120,
                        |u| !u.get_source_busy() && u.get_source_items().row_count() == 1,
                        |u| {
                            command(u, "select", 0);
                            until(
                                u,
                                120,
                                |u| !u.get_source_busy() && u.get_source_items().row_count() == 2,
                                |u| {
                                    shot(u, "folder");
                                    command(u, "select", 0);
                                    until(
                                        u,
                                        200,
                                        |_| audio_ready(""),
                                        |u| {
                                            shot(u, "playing");
                                            plugins::Store::local()
                                                .enable("folder-mount", false)
                                                .unwrap();
                                            until(
                                                u,
                                                140,
                                                |u| {
                                                    u.get_source_links().row_count() == 0
                                                        && u.get_source_items().row_count() == 0
                                                },
                                                |_| {
                                                    assert!(
                                                        side_b::provider::accounts().is_empty()
                                                    );
                                                    complete()
                                                },
                                            );
                                        },
                                    );
                                },
                            );
                        },
                    );
                },
            );
        },
    );
}
