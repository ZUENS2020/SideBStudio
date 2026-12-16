//! Exercise the actual hit areas, not the callbacks they are expected to hit.
use super::*;
use slint::platform::{PointerEventButton, WindowEvent};

fn press(u: &Studio, x: f32, y: f32) {
    let position = slint::LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    u.window()
        .dispatch_event(WindowEvent::PointerMoved { position });
    u.window()
        .dispatch_event(WindowEvent::PointerPressed { position, button });
    u.window()
        .dispatch_event(WindowEvent::PointerReleased { position, button });
    u.window().dispatch_event(WindowEvent::PointerExited);
}
fn size(u: &Studio) -> slint::LogicalSize {
    u.window().size().to_logical(u.window().scale_factor())
}
fn lights(u: &Studio, name: &str, y: f32) {
    u.set_window_focused(true);
    let img = u.window().take_snapshot().unwrap();
    let scale = u.window().scale_factor();
    // Use the colored rim around each glyph even if a physical mouse rests on it.
    let pixel = |x: f32| {
        img.as_slice()[(y * scale).round() as usize * img.width() as usize
            + ((x + 4.) * scale).round() as usize]
    };
    let (red, yellow, green) = (pixel(23.), pixel(43.), pixel(63.));
    assert!(
        red.r > red.g.saturating_add(55)
            && yellow.r > yellow.b.saturating_add(70)
            && green.g > green.r.saturating_add(55),
        "lights shifted in {name}: {red:?} {yellow:?} {green:?}"
    );
    shot(u, name);
}

pub(super) fn run(u: &Studio) {
    // Keep animations enabled here. The old test disabled the very transition
    // that exposed the library on the first frames after leaving mini.
    u.set_still(false);
    dispatch(u, "listen", 0);
    after(u, 600, |u| mini_roundtrip(u, 0));
}

fn mini_roundtrip(u: &Studio, round: u32) {
    assert_eq!(u.get_page(), 2);
    dispatch(u, "page", 4);
    after(u, 240, move |u| {
        assert_eq!(u.get_page(), 4);
        assert!(!u.get_underlay());
        assert_eq!(u.get_expansion(), 0.);
        if round == 0 {
            press(u, 63., 22.);
        } else {
            press(u, size(u).width - 26., 28.);
        }
        check_player(u, round, 0);
    });
}

fn check_player(u: &Studio, round: u32, frame: u32) {
    assert_eq!(u.get_page(), 2);
    assert!(
        !u.get_underlay(),
        "library visible in round {round} frame {frame}"
    );
    assert_eq!(u.get_expansion(), 1.);
    if matches!(frame, 1 | 8 | 28) {
        shot(u, &format!("restore-{round}-{frame}"));
    }
    if frame < 32 {
        after(u, 14, move |u| check_player(u, round, frame + 1));
    } else if round == 0 {
        mini_roundtrip(u, 1);
    } else {
        dispatch(u, "listen", 0);
        after(u, 500, |u| {
            assert!(u.get_underlay());
            library_controls(u);
        });
    }
}

fn library_controls(u: &Studio) {
    assert!(u.get_custom_frame());
    u.set_still(true);
    after(u, 330, |u| {
        lights(u, "regular", 30.);
        let initial = size(u);
        dispatch(u, "page", 4);
        after(u, 240, move |u| {
            assert!((size(u).width - 540.).abs() < 2.);
            lights(u, "mini", 22.);
            assert!((size(u).height - 146.).abs() < 2.);
            use slint::winit_030::WinitWindowAccessor;
            assert_eq!(
                u.window().with_winit_window(|w| w.is_resizable()),
                Some(false)
            );
            press(u, 474., 26.);
            assert!(u.get_mini_pinned());
            u.set_mini_line("朝焼けにほどける".into());
            u.set_mini_secondary("在朝霞中渐渐散开".into());
            press(u, 496., 50.);
            assert!(u.get_mini_translated());
            assert_eq!(u.get_mini_caption(), "在朝霞中渐渐散开");
            shot(u, "pinned-mini");
            u.set_actual_sub("制作人 · 专辑".into());
            u.set_mini_line("".into());
            assert!(u.get_mini_caption().is_empty());
            u.set_mini_secondary("".into());
            assert!(u.get_mini_caption().is_empty());
            u.set_mini_line("下一句".into());
            assert_eq!(u.get_mini_caption(), "下一句");
            u.set_mini_secondary("Next line".into());
            assert_eq!(u.get_mini_caption(), "Next line");
            press(u, 496., 50.);
            assert!(!u.get_mini_translated());
            press(u, 474., 26.);
            assert!(!u.get_mini_pinned());
            press(u, 63., 22.);
            after(u, 280, move |u| {
                assert_ne!(u.get_page(), 4);
                assert_eq!(
                    u.window().with_winit_window(|w| w.is_resizable()),
                    Some(true)
                );
                assert!((size(u).width - initial.width).abs() < 2.);
                #[cfg(windows)]
                minimize(u, initial);
                #[cfg(not(windows))]
                complete();
            });
        });
    });
}

#[cfg(windows)]
fn minimize(u: &Studio, initial: slint::LogicalSize) {
    use slint::winit_030::WinitWindowAccessor;
    press(u, 43., 30.);
    until(
        u,
        40,
        |u| {
            u.window()
                .with_winit_window(|w| w.is_minimized() == Some(true))
                == Some(true)
        },
        move |u| {
            u.window().set_minimized(false);
            after(u, 350, move |u| {
                assert!(!u.window().is_minimized());
                press(u, 63., 30.);
                when_zoomed(u, move |u| from_zoomed(u, initial));
            });
        },
    );
}

#[cfg(windows)]
fn when_zoomed(u: &Studio, done: impl FnOnce(&Studio) + 'static) {
    use slint::winit_030::WinitWindowAccessor;
    until(
        u,
        40,
        |u| u.window().with_winit_window(|w| w.is_maximized()) == Some(true),
        move |u| after(u, 230, done),
    );
}

#[cfg(windows)]
fn from_zoomed(u: &Studio, initial: slint::LogicalSize) {
    dispatch(u, "page", 4);
    after(u, 380, move |u| {
        assert!(!u.window().is_maximized() && size(u).width < 550.);
        press(u, 63., 22.);
        when_zoomed(u, move |u| {
            press(u, 63., 30.);
            after(u, 350, move |u| {
                let got = size(u);
                assert!(!u.window().is_maximized());
                assert!(
                    (got.width - initial.width).abs() < 2.
                        && (got.height - initial.height).abs() < 2.,
                    "restore {got:?}, expected {initial:?}"
                );
                complete();
            });
        });
    });
}

// A synthetic pointer inside Slint cannot initiate an OS titlebar drag.
// An opt-in check compares this window's actual origin around a manual drag.
pub(super) fn manual_drag(u: &Studio, mini: bool) {
    if mini {
        dispatch(u, "page", 4);
    }
    after(u, 500, |u| {
        let start = u.window().position();
        std::fs::write(home().join("origin.txt"), format!("{start:?}")).unwrap();
        until(
            u,
            900,
            move |u| {
                let pos = u.window().position();
                pos.x.abs_diff(start.x).max(pos.y.abs_diff(start.y)) > 15
            },
            |u| {
                after(u, 450, |u| {
                    std::fs::write(
                        home().join("result.txt"),
                        format!("{:?}", u.window().position()),
                    )
                    .unwrap();
                    complete();
                })
            },
        );
    });
}
