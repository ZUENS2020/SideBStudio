//! Exercise native table, gesture, queue and lyric actions without starting audio.
use super::*;
use slint::platform::{PointerEventButton, WindowEvent};

const COMMAND: &str = "cmd:song-columns.describe";

pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    load_root(u, false);
    until(u, 260, indexed, |u| {
        APP.with_borrow_mut(|a| {
            a.d.s.queue = (0..a.d.tracks.len().min(12)).collect();
            a.d.s.cursor = 0;
        });
        dispatch(u, "nav", 3);
        assert!(u.get_double_command().is_empty(), "gestures must be opt-in");
        assert!(u.get_queue_commands() && u.get_line_commands());
        assert_eq!(u.get_track_columns().row_count(), 2);
        assert_eq!(u.get_track_columns().row_data(0).unwrap().field, "format");
        assert_eq!(u.get_track_columns().row_data(1).unwrap().field, "plays");
        after(u, 680, |u| {
            assert!(u.get_songs().row_count() >= 3);
            assert_eq!(u.get_songs().row_data(0).unwrap().file_type, "MP3");
            shot(u, "columns");
            dispatch(u, "page", 15);
            after(u, 400, |u| {
                shot(u, "gesture-preference");
                u.invoke_choose_owner("double-click".into(), COMMAND.into());
                assert_eq!(u.get_double_command(), COMMAND);
                dispatch(u, "nav", 3);
                after(u, 500, gesture);
            })
        });
    })
}

fn pointer(u: &Studio, x: f32, y: f32, button: PointerEventButton) {
    let position = slint::LogicalPosition::new(x, y);
    let w = u.window();
    w.dispatch_event(WindowEvent::PointerMoved { position });
    w.dispatch_event(WindowEvent::PointerPressed { position, button });
    w.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn gesture(u: &Studio) {
    let target = u.get_songs().row_data(1).unwrap().title;
    for _ in 0..2 {
        pointer(u, 374., 224., PointerEventButton::Left);
    }
    assert!(!u.get_playing());
    assert_eq!(u.get_widget_key(), "song-columns.inspector");
    // Change preview and queue *while the script is running*.
    APP.with_borrow_mut(|a| {
        a.d.focus = 2;
        a.d.s.cursor = 2;
    });
    until(
        u,
        100,
        |u| u.get_widget_rows().row_count() == 2,
        move |u| {
            assert_eq!(u.get_widget_title(), target);
            u.invoke_plugin_action("event:inspect".into(), "same".into());
            after(u, 540, move |u| {
                assert_eq!(u.get_widget_title(), target);
                shot(u, "selected");
                u.set_widget_key("".into());
                u.invoke_choose_owner("double-click".into(), "default".into());
                assert!(u.get_double_command().is_empty());
                APP.with_borrow_mut(|a| a.d.s.cursor = 0);
                dispatch(u, "track-actions", 1);
                assert!(u.get_command_items().iter().any(|c| c.key == COMMAND));
                APP.with_borrow_mut(|a| a.d.focus = 2);
                u.set_drawer(false);
                assert!(u.invoke_context_command(COMMAND.into()));
                until(
                    u,
                    100,
                    |u| u.get_widget_rows().row_count() == 2,
                    move |u| {
                        assert_eq!(u.get_widget_title(), target);
                        u.set_widget_key("".into());
                        dispatch(u, "panel", 0);
                        after(u, 500, queue);
                    },
                );
            });
        },
    )
}

fn queue(u: &Studio) {
    assert!(u.get_panel());
    shot(u, "queue");
    let size = u.window().size().to_logical(u.window().scale_factor());
    folders::click(u, size.width - 181., 48.);
    assert!(u.get_drawer());
    assert!(u.get_command_items().iter().any(|c| c.key == COMMAND));
    after(u, 320, |u| {
        shot(u, "queue-commands");
        u.set_drawer(false);
        dispatch(u, "panel", 0);
        dispatch(u, "listen", 0);
        until(
            u,
            180,
            |u| u.get_verses().row_count() > 1,
            |u| after(u, 850, lyrics),
        );
    })
}
fn lyrics(u: &Studio) {
    shot(u, "lyrics");
    let size = u.window().size().to_logical(u.window().scale_factor());
    let point = u.get_position();
    pointer(
        u,
        size.width * 0.63,
        size.height * 0.4,
        PointerEventButton::Right,
    );
    until(
        u,
        70,
        |u| u.get_drawer(),
        move |u| {
            assert_eq!(point, u.get_position());
            assert_eq!(u.get_menu_title(), "歌词行操作");
            after(u, 300, |u| {
                shot(u, "line-menu");
                u.set_drawer(false);
                assert!(u.invoke_context_command(COMMAND.into()));
                until(
                    u,
                    100,
                    |u| u.get_widget_rows().row_count() == 3,
                    |u| {
                        assert_eq!(u.get_widget_rows().row_data(2).unwrap().label, "第 1 行");
                        assert!(!u.get_playing());
                        after(u, 420, |u| {
                            shot(u, "line");
                            complete()
                        })
                    },
                )
            });
        },
    );
}
