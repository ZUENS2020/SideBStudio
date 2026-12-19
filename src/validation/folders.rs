//! Run only with a dedicated SIDEB_HOME. All writable destinations are created
//! under it. Never add songs to SIDEB_FIXTURES or the user's actual library.
use super::*;
use slint::platform::{PointerEventButton, WindowEvent};
use std::{fs, path::PathBuf};

fn pair(u: &Studio, start: (f32, f32), end: (f32, f32)) {
    let from = slint::LogicalPosition::new(start.0, start.1);
    let to = slint::LogicalPosition::new(end.0, end.1);
    let button = PointerEventButton::Left;
    let w = u.window();
    w.dispatch_event(WindowEvent::PointerMoved { position: from });
    w.dispatch_event(WindowEvent::PointerPressed {
        position: from,
        button,
    });
    if start != end {
        // A single coalesced motion must be enough to drag a selection.
        w.dispatch_event(WindowEvent::PointerMoved { position: to });
    }
    w.dispatch_event(WindowEvent::PointerReleased {
        position: to,
        button,
    });
    w.dispatch_event(WindowEvent::PointerExited);
}

pub(super) fn click(u: &Studio, x: f32, y: f32) {
    pair(u, (x, y), (x, y));
}

fn key(u: &Studio, key: slint::platform::Key) {
    u.window()
        .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    u.window()
        .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
}
fn ctrl_click(u: &Studio, key: slint::platform::Key, y: f32) {
    u.window()
        .dispatch_event(WindowEvent::KeyPressed { text: key.into() });
    click(u, 399., y);
    u.window()
        .dispatch_event(WindowEvent::KeyReleased { text: key.into() });
}
fn song_commands(u: &Studio) {
    use slint::platform::Key;
    let sz = u.window().size().to_logical(u.window().scale_factor());
    click(u, sz.width - 61., 171.);
    assert!(u.get_drawer());
    assert_eq!(u.get_command_items().row_data(0).unwrap().key, "insert");
    assert!(
        !(0..u.get_command_items().row_count()).any(|i| u
            .get_command_items()
            .row_data(i)
            .unwrap()
            .key
            == "delete")
    );
    after(u, 210, |u| {
        shot(u, "track-menu");
        for _ in 0..4 {
            key(u, Key::DownArrow);
        }
        key(u, Key::Return);
        assert_eq!(u.get_source_dialog(), 2);
        assert_eq!(u.get_copy_count(), 1);
        key(u, Key::Escape);
        assert_eq!(u.get_source_dialog(), 0);
        ctrl_click(u, Key::Control, 171.);
        assert_eq!(u.get_marks(), 1);
        ctrl_click(u, Key::Shift, 224.);
        assert_eq!(u.get_marks(), 2);
        assert!(APP.with_borrow(|a| a.d.current().is_none()));
        after(u, 230, |u| {
            shot(u, "folder-selection");
            let sz = u.window().size().to_logical(u.window().scale_factor());
            click(u, sz.width - 211., 53.);
            assert!(u.get_create());
            assert_eq!(u.get_editor(), "marked");
            dispatch(u, "submit-list", 0);
            assert!(u.get_create() && !u.get_form_error().is_empty());
            u.set_target("通勤".into());
            dispatch(u, "submit-list", 0);
            assert!(!u.get_create());
            assert_eq!(u.get_marks(), 0);
            APP.with_borrow(|a| {
                assert_eq!(a.d.s.lists["通勤"], a.d.view[..2]);
                assert!(a.d.current().is_none());
            });
            // The add picker must use the selected source even when the
            // playback cursor moves while the user is choosing a destination.
            let queue = APP.with_borrow_mut(|a| {
                let q = vec![a.d.view[3], a.d.view[1], a.d.view[3]];
                a.d.s.queue = q.clone();
                a.d.s.cursor = 0;
                q
            });
            dispatch(u, "save-now", 0);
            APP.with_borrow_mut(|a| a.d.s.cursor = 1);
            u.set_target("测试歌单".into());
            dispatch(u, "submit-list", 0);
            APP.with_borrow(|a| assert_eq!(a.d.s.lists["测试歌单"], [queue[0]]));
            for (action, index) in [("save-slot", 1), ("save-queue", 0)] {
                dispatch(u, action, index);
                u.set_target("测试歌单".into());
                dispatch(u, "submit-list", 0);
            }
            APP.with_borrow_mut(|a| {
                assert_eq!(a.d.s.lists["测试歌单"], queue[..2]);
                assert_eq!(a.d.s.queue, queue);
                assert_eq!(a.d.s.cursor, 1);
                a.d.s.lists.remove("测试歌单");
                a.d.s.queue.clear();
                a.d.s.cursor = 0;
                a.d.error.clear();
                sync(u, a);
            });
            let point = slint::LogicalPosition::new(399., 171.);
            let button = PointerEventButton::Right;
            u.window().dispatch_event(WindowEvent::PointerPressed {
                position: point,
                button,
            });
            u.window().dispatch_event(WindowEvent::PointerReleased {
                position: point,
                button,
            });
            assert!(u.get_drawer());
            key(u, Key::DownArrow);
            key(u, Key::DownArrow);
            key(u, Key::DownArrow);
            key(u, Key::Return);
            assert_eq!(u.get_editor(), "save");
            assert!(u.get_create());
            after(u, 210, |u| {
                shot(u, "add-to-playlist");
                key(u, Key::Escape);
                assert!(!u.get_create());
                dispatch(u, "mark", 0);
                dispatch(u, "range", 1);
                after(u, 180, |u| {
                    pair(u, (399., 171.), (105., 523.));
                    after(u, 160, |u| {
                        until(u, 140, |u| indexed(u) && qty(u, 1) == 2, after_drag)
                    });
                });
            });
        });
    });
}

fn qty(u: &Studio, i: usize) -> i32 {
    u.get_sources().row_data(i).unwrap().count
}

pub(super) fn run(u: &Studio, manual: bool) {
    let first = home().join("日常");
    let second = home().join("收藏");
    let external = home().join("待选");
    for p in [&first, &second, &external] {
        fs::create_dir(p).unwrap();
    }
    let original = PathBuf::from(std::env::var_os("SIDEB_FIXTURES").unwrap()).join("Test 夜行.wav");
    for song in ["晨光.wav", "冬日.wav", "午后.wav", "夜景.wav"] {
        fs::copy(&original, first.join(song)).unwrap();
    }
    fs::write(first.join("晨光.lrc"), "[00:03]morning").unwrap();
    fs::write(first.join("cover.jpg"), b"cover").unwrap();
    for song in ["A.wav", "B.wav"] {
        fs::copy(&original, external.join(song)).unwrap();
    }
    APP.with_borrow_mut(|a| {
        source_ui::add(
            u,
            a,
            vec![
                first.to_str().unwrap().into(),
                second.to_str().unwrap().into(),
                first.to_str().unwrap().into(),
            ],
        );
        sync(u, a);
    });
    until(u, 160, indexed, move |u| {
        after(u, 380, move |u| {
            assert_eq!(u.get_heading(), "全部歌曲");
            assert_eq!(u.get_sources().row_count(), 2);
            assert_eq!(u.get_songs().row_count(), 4);
            assert_eq!((qty(u, 0), qty(u, 1)), (4, 0));
            assert_eq!(u.invoke_drop_at(98., 490.), 0);
            assert_eq!(u.invoke_drop_at(98., 523.), 1);
            assert_eq!(u.invoke_drop_at(680., 220.), -1);
            if manual {
                fs::write(home().join("ready"), "1").unwrap();
                after(u, 240000, |_| complete());
                return;
            }
            shot(u, "collections");
            click(u, 65., 457.);
            assert!(u.get_folders_collapsed());
            assert_eq!(u.invoke_drop_at(98., 490.), -1);
            assert_eq!(u.get_source_dialog(), 0);
            after(u, 300, |u| {
                shot(u, "folders-closed");
                click(u, 57., 500.);
                assert!(u.get_playlists_collapsed());
                click(u, 57., 500.);
                assert!(!u.get_playlists_collapsed());
                click(u, 65., 457.);
                assert!(!u.get_folders_collapsed());
                after(u, 300, |u| {
                    assert_eq!(u.invoke_drop_at(98., 523.), 1);
                    click(u, 100., 523.);
                    assert_eq!(u.get_collection(), 1);
                    assert_eq!(u.get_heading(), "收藏");
                    assert_eq!(u.invoke_drop_at(680., 220.), 1);
                    after(u, 200, |u| {
                        shot(u, "folder-empty");
                        click(u, 100., 490.);
                        assert_eq!(u.get_collection(), 0);
                        assert_eq!(u.get_songs().row_count(), 4);
                        after(u, 190, song_commands);
                    });
                });
            });
        })
    });
}

fn after_drag(u: &Studio) {
    assert!(APP.with_borrow(|a| a.d.current().is_none()));
    assert_eq!((qty(u, 0), qty(u, 1)), (4, 2));
    click(u, 92., 523.);
    assert_eq!(u.get_collection(), 1);
    let mut native = crate::drop_files::FileDrop::default();
    let external = home().join("待选");
    let i = u.invoke_drop_at(600., 225.);
    native.push(u, i, external.join("A.wav"));
    native.push(u, -1, external.join("B.wav"));
    after(u, 260, move |u| {
        drop(native);
        until(
            u,
            140,
            |u| indexed(u) && qty(u, 1) == 4,
            |u| {
                assert_eq!(u.get_songs().row_count(), 4);
                dispatch(u, "nav", 3);
                assert_eq!(u.get_songs().row_count(), 8);
                assert_eq!(u.get_collection(), -1);
                dispatch(u, "mark", 2);
                dispatch(u, "copy-selection", 0);
                assert_eq!(u.get_copy_count(), 1);
                after(u, 230, |u| {
                    shot(u, "folder-destinations");
                    dispatch(u, "destination", 1);
                    until(
                        u,
                        140,
                        |u| indexed(u) && qty(u, 1) == 5,
                        |u| {
                            let sz = u.window().size().to_logical(u.window().scale_factor());
                            click(u, sz.width - 48., 53.);
                            assert!(u.get_drawer());
                            let items = u.get_command_items();
                            let idx = (0..items.row_count())
                                .find(|&i| items.row_data(i).unwrap().key == "folders")
                                .unwrap();
                            for _ in 0..=idx {
                                key(u, slint::platform::Key::DownArrow);
                            }
                            key(u, slint::platform::Key::Return);
                            assert_eq!(u.get_source_dialog(), 1);
                            after(u, 230, |u| {
                                shot(u, "folder-management");
                                let size = u.window().size().to_logical(u.window().scale_factor());
                                click(u, size.width / 2. + 196., size.height / 2. + 34.);
                                assert_eq!(u.get_source_dialog(), 3);
                                after(u, 210, move |u| {
                                    shot(u, "folder-confirmation");
                                    click(u, size.width / 2. + 140., size.height / 2. + 70.);
                                    assert_eq!(u.get_source_dialog(), 0);
                                    assert_eq!(u.get_sources().row_count(), 1);
                                    assert_eq!(u.get_songs().row_count(), 4);
                                    assert_eq!(
                                        fs::read_dir(home().join("收藏")).unwrap().count(),
                                        5
                                    );
                                    assert_eq!(
                                        fs::read_dir(home().join("日常")).unwrap().count(),
                                        6
                                    );
                                    dispatch(u, "scan", 0);
                                    until(u, 120, indexed, |u| {
                                        assert_eq!(u.get_songs().row_count(), 4);
                                        complete();
                                    });
                                });
                            });
                        },
                    );
                });
            },
        );
    });
}
