//! Snapshot the real shell with a disposable music folder, without starting playback.
use super::*;

pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    load_root(u, false);
    until(u, 300, indexed, |u| {
        // Fill the real queue from the disposable folder, keeping audio paused.
        APP.with_borrow_mut(|a| {
            a.d.s.queue = (0..a.d.tracks.len().min(12)).collect();
            a.d.s.cursor = 0;
        });
        dispatch(u, "nav", 7);
        capture(
            u,
            &[
                ("home", "panel", 0),
                ("queue", "close-queue", 3),
                ("songs", "track-actions", 0),
                ("track-menu", "edit-list", 0),
                ("editor", "open-folders", 0),
                ("folders", "dismiss-folders", 2),
                ("albums", "nav", 1),
                ("artists", "page", 16),
                ("general", "page", 15),
                ("plugins", "page", 18),
                ("shortcuts", "page", 5),
                ("about", "settings-back", 0),
                ("restored", "nav", 7),
                ("library", "listen", 0),
                ("player", "panel", 0),
                ("player-queue", "", 0),
            ],
        );
    })
}

fn capture(u: &Studio, pages: &'static [(&'static str, &'static str, i32)]) {
    let Some((&(name, event, n), rest)) = pages.split_first() else {
        return complete();
    };
    after(u, 620, move |u| {
        until(
            u,
            180,
            |_| APP.with_borrow(|a| a.shelf.art_ready()),
            move |u| {
                if name == "home" {
                    assert_eq!(u.get_browser(), 12);
                    assert!(u.get_albums().row_count() > 0);
                }
                shot(u, name);
                if name == "plugins" && u.get_addons().row_count() > 0 {
                    let size = u.window().size().to_logical(u.window().scale_factor());
                    let side = (size.width * 0.19).clamp(197., 238.);
                    let offset = side
                        + 31.
                        + ((size.width - side - 62. - (size.width - side - 82.).min(804.)) * 0.5)
                            .floor();
                    let id = u.get_addons().row_data(0).unwrap().id;
                    assert!(!u.invoke_addon_details(id).is_empty());
                    folders::click(u, offset + 90., 152.);
                    after(u, 220, move |u| {
                        shot(u, "details");
                        folders::click(u, offset + 90., 152.);
                        dispatch(u, event, n);
                        capture(u, rest);
                    });
                    return;
                }
                match event {
                    "close-queue" => {
                        assert!(u.get_panel() && u.get_queue_count() == 12);
                        dispatch(u, "panel", 0);
                        dispatch(u, "nav", n);
                    }
                    "edit-list" => {
                        assert!(u.get_drawer());
                        u.set_drawer(false);
                        u.invoke_named("editor".into(), "create".into());
                    }
                    "open-folders" => {
                        assert!(u.get_create());
                        u.set_create(false);
                        u.set_source_dialog(1);
                    }
                    "dismiss-folders" => {
                        u.set_source_dialog(0);
                        dispatch(u, "nav", n);
                    }
                    "" => (),
                    _ => dispatch(u, event, n),
                }
                capture(u, rest)
            },
        );
    });
}

/// Exercise the actual scroll viewport with fifty independent contributions.
pub(super) fn scroll_many(u: &Studio) {
    use slint::platform::WindowEvent;
    assert!(home().join("test-ui.flag").is_file());
    dispatch(u, "nav", 7);
    after(u, 450, |u| {
        assert_eq!(u.get_inline_lines(), 50);
        assert_eq!(u.get_inline_blocks().row_count(), 150);
        assert_eq!(u.get_key_names().row_count(), actions::CORE.len() + 50);
        let wheel = |u: &Studio, delta_y: f32| {
            u.window().dispatch_event(WindowEvent::PointerScrolled {
                position: slint::LogicalPosition::new(534., 321.),
                delta_x: 0.,
                delta_y,
            });
        };
        shot(u, "top");
        wheel(u, -9000.);
        after(u, 540, move |u| {
            assert!(
                u.get_home_scroll() < -3000.,
                "offset {}",
                u.get_home_scroll()
            );
            shot(u, "bottom");
            // Exercise the last mounted row rather than bypassing hit testing.
            folders::click(u, 376., 111.);
            after(u, 280, |u| {
                assert_eq!(u.get_browser(), 1);
                shot(u, "songs");
                complete();
            });
        });
    });
}
