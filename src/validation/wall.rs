//! Real input, real renderer and the standard transport, on a private test
//! profile with local demo tracks. Keep screenshots out of the timing pass.
use super::*;
use slint::{
    LogicalPosition as Point,
    platform::{PointerEventButton, WindowEvent},
};

fn pos(u: &Studio, x: f32, y: f32) -> Point {
    Point::new(u.get_wall_width() * x, u.get_wall_height() * y)
}
fn point(u: &Studio, p: Point) {
    u.window()
        .dispatch_event(WindowEvent::PointerMoved { position: p });
}
fn press(u: &Studio, p: Point) {
    point(u, p);
    u.window().dispatch_event(WindowEvent::PointerPressed {
        position: p,
        button: PointerEventButton::Left,
    });
}
fn release(u: &Studio, p: Point) {
    u.window().dispatch_event(WindowEvent::PointerReleased {
        position: p,
        button: PointerEventButton::Left,
    });
}
fn wheel(u: &Studio, p: Point, delta_y: f32) {
    point(u, p);
    u.window().dispatch_event(WindowEvent::PointerScrolled {
        position: p,
        delta_x: 0.,
        delta_y,
    });
}
fn enter(u: &Studio) {
    assert!(!u.get_wall_active());
    folders::click(u, u.get_wall_width() - 47., 48.);
    assert!(u.get_wall_active());
}
fn exit(u: &Studio) {
    folders::click(u, u.get_wall_width() - 37., 36.);
    assert!(!u.get_wall_active());
    assert_eq!(u.get_wall_cells().row_count(), 0);
    assert!(u.get_albums().row_count() > 0);
}
fn ready(u: &Studio) -> bool {
    u.get_wall_cells().row_count() > 0 && APP.with_borrow(|a| a.shelf.art_ready())
}

pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    dispatch(u, "nav", 7);
    until(
        u,
        200,
        |u| indexed(u) && u.get_albums().row_count() > 0,
        |u| {
            match std::env::var("SIDEB_PROBE").as_deref() {
                #[cfg(windows)]
                Ok("wall-film") => return motion(u),
                Ok("wall-lifecycle") => return lifecycle(u),
                _ => {}
            }
            enter(u);
            until(u, 400, ready, |u| {
                match std::env::var("SIDEB_PROBE").as_deref() {
                    Ok("wall-pan") => after(u, 450, pan),
                    Ok("wall-hover") => after(u, 350, hover),
                    Ok("wall-zoom") => zoom_probe(u),
                    _ => after(u, 350, inspect),
                }
            });
        },
    );
}

fn phase(tag: &'static str) {
    mark(tag, Duration::ZERO);
    std::fs::write(home().join("phase"), tag).unwrap();
}

fn detached(u: &Studio) {
    assert!(!APP.with_borrow(|a| a.shelf.wall_mounted()));
    assert_eq!(u.get_wall_cells().row_count(), 0);
}

// Include a transition through the player, rapid re-entry during decode,
// and enough idle time to detect retained resources on the normal page.
fn lifecycle(u: &Studio) {
    detached(u);
    phase("home");
    // Establish a reference after visiting the normal player once, so
    // first-time font, shader and player allocations are present on both sides.
    after(u, 2400, |u| {
        dispatch(u, "listen", 0);
        phase("player-before");
    });
    after(u, 6600, |u| {
        dispatch(u, "listen", 0);
        phase("home-before");
    });
    after(u, 10800, |u| {
        detached(u);
        phase("wall");
        enter(u);
        until(u, 300, ready, |u| {
            wheel(u, pos(u, 0.38, 0.54), -260.);
            after(u, 1250, player_round_trip);
        });
    });
}

fn player_round_trip(u: &Studio) {
    let last = u.get_wall_pose();
    phase("player-after");
    dispatch(u, "listen", 0);
    after(u, 850, |u| {
        assert_eq!(u.get_page(), 2);
        detached(u);
    });
    after(u, 4300, move |u| {
        detached(u);
        phase("back");
        dispatch(u, "listen", 0);
        after(u, 850, move |u| {
            assert!(u.get_wall_active());
            let restored = u.get_wall_pose();
            assert!((last.unit - restored.unit).abs() < 0.01);
            assert!((last.x - restored.x).abs() < 0.1 && (last.y - restored.y).abs() < 0.1);
            exit(u);
            rapid_reentry(u);
        });
    });
}

fn rapid_reentry(u: &Studio) {
    detached(u);
    phase("rapid");
    for i in 0..6 {
        after(u, 150 + i * 440, enter);
        after(u, 310 + i * 440, |u| {
            exit(u);
            detached(u);
        });
    }
    after(u, 3100, |u| {
        detached(u);
        phase("home-after");
    });
    after(u, 7800, |u| {
        detached(u);
        assert!(u.get_albums().row_count() > 0);
        report();
        complete();
    });
}

fn targets(u: &Studio) -> Vec<(i32, Point, i32)> {
    let pose = u.get_wall_pose();
    let mut hits = Vec::new();
    for (slot, cell) in u.get_wall_cells().iter().enumerate() {
        let x = pose.x + (cell.col as f32 + cell.span as f32 * 0.5) * pose.unit;
        let y = pose.y + (cell.row as f32 + cell.span as f32 * 0.5) * pose.unit;
        if x > 32. && x < u.get_wall_width() - 32. && y > 92. && y < u.get_dock_y() - 25. {
            hits.push((slot as i32, Point::new(x, y), cell.id));
        }
    }
    hits
}

// Regular, uncaptured movement and a drag exercise different TouchArea events.
// Check the model and transport independently of the recorded demonstration.
fn hover(u: &Studio) {
    let original = u.get_wall_current();
    mark("sweep", Duration::ZERO);
    let targets = targets(u);
    for &(slot, p, _) in &targets {
        point(u, p);
        assert_eq!(u.get_wall_highlight(), slot, "no mouse button held");
        assert_eq!(
            u.get_wall_preview(),
            -1,
            "fast sweep should not unfold labels"
        );
    }
    let &(slot, p, id) = targets.iter().find(|hit| hit.2 != original).unwrap();
    // Cross one large sleeve slowly enough to exceed the dwell, without
    // stopping. The outline tracks it, while the caption waits for rest.
    point(u, Point::new(p.x - 24., p.y));
    after(u, 60, move |u| point(u, p));
    after(u, 121, move |u| {
        assert_eq!(u.get_wall_highlight(), slot);
        assert_eq!(u.get_wall_preview(), -1, "still crossing the same cover");
        mark("rest", Duration::ZERO);
    });
    after(u, 420, move |u| {
        assert_eq!(u.get_wall_preview(), slot);
        assert_eq!(u.get_wall_current(), original);
        mark("survey", Duration::ZERO);
        shot(u, "hover");
        point(u, Point::new(p.x + 24., p.y));
        assert_eq!(u.get_wall_preview(), slot, "approaching the play action");
        point(u, Point::new(u.get_wall_width() * 0.5, 26.));
        after(u, 140, move |u| {
            assert_eq!(u.get_wall_highlight(), -1, "title bar");
            assert_eq!(u.get_wall_preview(), -1);
            point(u, p);
            point(u, Point::new(u.get_dock_x() + 84., u.get_dock_y() + 27.));
            after(u, 150, move |u| check_leave(u, p, id));
        });
    });
}

fn check_leave(u: &Studio, p: Point, id: i32) {
    assert_eq!(u.get_wall_highlight(), -1, "the transport owns the pointer");
    point(u, p);
    u.window().dispatch_event(WindowEvent::PointerExited);
    after(u, 180, move |u| {
        assert_eq!(u.get_wall_preview(), -1, "exit cancels delayed reveal");
        press(u, p);
        release(u, p);
        assert_eq!(u.get_wall_current(), id);
        until(
            u,
            80,
            |_| APP.with_borrow(|a| a.d.playback_time() > 0.25),
            move |u| test_transport(u, p, id),
        );
    });
}

fn test_transport(u: &Studio, p: Point, id: i32) {
    assert_eq!(u.get_wall_marker(), u.get_wall_highlight());
    shot(u, "active");
    let before = APP.with_borrow(|a| a.d.playback_time());
    press(u, p);
    release(u, p);
    assert!(!u.get_playing());
    press(u, p);
    release(u, p);
    assert!(u.get_playing());
    assert!(
        APP.with_borrow(|a| a.d.playback_time()) >= before - 0.04,
        "continue the same stream"
    );
    hover_drag(u, id, p);
}

fn hover_drag(u: &Studio, id: i32, p: Point) {
    let q = Point::new(
        p.x + if p.x > u.get_wall_width() / 2. {
            -105.
        } else {
            105.
        },
        p.y,
    );
    press(u, p);
    point(u, q);
    after(u, 190, move |u| {
        assert!(u.get_wall_dragging());
        assert_eq!(u.get_wall_preview(), -1, "dragging hides actions");
        release(u, q);
        assert_eq!(u.get_wall_current(), id);
        wheel(u, q, -1500.);
        wheel(u, q, -1500.);
        after(u, 850, move |u| {
            let cells = u.get_wall_cells();
            let (slot, at, _) = targets(u)
                .into_iter()
                .min_by_key(|h| cells.row_data(h.0 as usize).unwrap().span)
                .unwrap();
            point(u, at);
            after(u, 340, move |u| {
                assert_eq!(u.get_wall_preview(), slot);
                shot(u, "compact");
                let context = |to| {
                    let button = PointerEventButton::Right;
                    point(u, at);
                    u.window().dispatch_event(WindowEvent::PointerPressed {
                        position: at,
                        button,
                    });
                    point(u, to);
                    u.window().dispatch_event(WindowEvent::PointerReleased {
                        position: to,
                        button,
                    });
                };
                let other = targets(u).into_iter().find(|hit| hit.0 != slot).unwrap().1;
                context(other);
                assert!(!u.get_drawer(), "never open a different song on release");
                context(at);
                assert!(u.get_drawer());
                assert_eq!(u.get_wall_preview(), -1, "context menu owns pointer");
                assert_eq!(u.get_wall_current(), id);
                report();
                complete();
            });
        });
    });
}

fn inspect(u: &Studio) {
    assert!((2. * u.get_dock_x() + u.get_dock_w() - u.get_wall_width()).abs() < 2.);
    shot(u, "wall");
    let p = pos(u, 0.72, 0.52);
    let before = u.get_wall_pose().x;
    let song = u.get_wall_current();
    // A click in the title strip or in the padding of the light island
    // must not play whichever cover happens to be underneath.
    folders::click(u, 150., 36.);
    folders::click(u, 93., 36.);
    assert_eq!(u.get_wall_current(), song);
    press(u, p);
    let q = pos(u, 0.38, 0.42);
    point(u, q);
    after(u, 60, move |u| {
        let dragged = u.get_wall_pose();
        assert!(dragged.dragging && dragged.x < before - 100.);
        assert_eq!(u.get_wall_current(), song);
        point(u, pos(u, 0.31, 0.4));
        release(u, pos(u, 0.31, 0.4));
        after(u, 70, move |u| {
            let view = u.get_wall_pose();
            assert!(!view.dragging && view.x < dragged.x);
            assert_eq!(u.get_wall_current(), song);
            // Hit the image seen on this frame, including during inertia.
            let (at, id) = u
                .get_wall_cells()
                .iter()
                .filter_map(|s| {
                    let x = view.x + (s.col as f32 + s.span as f32 * 0.5) * view.unit;
                    let y = view.y + (s.row as f32 + s.span as f32 * 0.5) * view.unit;
                    (x > 70.
                        && x < u.get_wall_width() - 70.
                        && y > 120.
                        && y < u.get_wall_height() - 95.
                        && s.id != song
                        && s.art.size().width > 0)
                        .then_some((Point::new(x, y), s.id))
                })
                .next()
                .expect("a visible cover");
            folders::click(u, at.x, at.y);
            assert_eq!(u.get_wall_current(), id);
            let pivot = pos(u, 0.63, 0.42);
            wheel(u, pivot, -1000.);
            wheel(u, pivot, -1000.);
            after(u, 780, move |u| {
                let shrunk = u.get_wall_pose();
                assert!(shrunk.unit < view.unit * 0.6);
                assert!(u.get_wall_cells().row_count() < 310);
                let anchor = |x: f32, unit: f32| (pivot.x - x) / unit;
                assert!((anchor(view.x, view.unit) - anchor(shrunk.x, shrunk.unit)).abs() < 0.001);
                assert_eq!(u.get_wall_current(), id);
                until(u, 600, ready, move |u| {
                    shot(u, "dense");
                    wheel(u, pivot, 430.);
                    after(u, 720, move |u| {
                        assert!(u.get_wall_pose().unit > shrunk.unit);
                        assert_eq!(u.get_wall_current(), id);
                        exit(u);
                        after(u, 480, |u| {
                            shot(u, "home");
                            report();
                            complete();
                        });
                    });
                });
            });
        });
    });
}

#[cfg(windows)]
fn motion(u: &Studio) {
    recorder::capture(u, 600);
    let at = |ms: u64, f: fn(&Studio)| after(u, 1100 + ms, f);
    let glide = |start: u64, duration: u64, from: [f32; 2], to: [f32; 2]| {
        let frames = duration * 120 / 1000;
        for i in 0..=frames {
            after(u, 1100 + start + i * duration / frames, move |u| {
                let t = i as f32 / frames as f32;
                let blend = t * t * (3. - 2. * t);
                let axis = |k: usize| from[k] + (to[k] - from[k]) * blend;
                point(u, pos(u, axis(0), axis(1)));
            });
        }
    };
    at(440, enter);
    glide(940, 380, [0.76, 0.29], [0.54, 0.33]);
    glide(1850, 300, [0.54, 0.33], [0.79, 0.35]);
    at(2680, |u| press(u, pos(u, 0.79, 0.35)));
    at(2810, |u| release(u, pos(u, 0.79, 0.35)));
    glide(3330, 285, [0.79, 0.35], [0.73, 0.46]);
    at(3630, |u| press(u, pos(u, 0.73, 0.46)));
    glide(3660, 625, [0.73, 0.46], [0.29, 0.53]);
    at(4295, |u| release(u, pos(u, 0.29, 0.53)));
    for (start, delta) in [(4960, -145.), (7700, 145.)] {
        for i in 0..6 {
            after(u, 1100 + start + i * 54, move |u| {
                wheel(u, pos(u, 0.29, 0.53), delta)
            });
        }
    }
    glide(5740, 350, [0.29, 0.53], [0.65, 0.58]);
    glide(6620, 430, [0.65, 0.58], [0.29, 0.53]);
    glide(8540, 455, [0.29, 0.53], [0.61, 0.38]);
    at(9580, exit);
}

// Record actual texture and display widths at the end of a draw, without
// a framebuffer readback. Always use the same physical tile across a zoom.
fn zoom_probe(u: &Studio) {
    let weak = u.as_weak();
    u.window()
        .set_rendering_notifier(move |state, _| {
            if !matches!(state, slint::RenderingState::AfterRendering) {
                return;
            }
            let Some(u) = weak.upgrade() else { return };
            let slot = u.get_wall_highlight();
            if let Ok(i) = usize::try_from(slot)
                && let Some(cell) = u.get_wall_cells().row_data(i)
            {
                let size = u.get_wall_unit() * cell.span as f32 - u.get_wall_seam();
                let physical = size * u.window().scale_factor();
                mark("screen-px", Duration::from_micros(physical.round() as u64));
                mark(
                    "texture-px",
                    Duration::from_micros(cell.art.size().width.into()),
                );
            }
        })
        .unwrap();
    zoom_round(u, 0);
}

fn zoom_round(u: &Studio, round: usize) {
    let center = pos(u, 0.5, 0.5);
    for _ in 0..2 {
        wheel(u, center, -1000.);
    }
    after(u, 900, move |u| {
        until(u, 250, ready, move |u| {
            let near = pos(u, 0.82, 0.34);
            let cells = u.get_wall_cells();
            let (slot, p, id) = targets(u)
                .into_iter()
                .filter(|(slot, _, _)| cells.row_data(*slot as usize).unwrap().art.size().width > 0)
                .min_by_key(|(_, p, _)| (p.x - near.x).hypot(p.y - near.y) as i32)
                .expect("the zoom fixture needs artwork");
            point(u, p);
            assert_eq!(u.get_wall_highlight(), slot);
            let first = cells.row_data(slot as usize).unwrap().art.size().width;
            let steps = [1, 6, 1][round];
            let delta = [900., 145., 120.][round];
            mark("zoom-from", Duration::from_micros(first.into()));
            for i in 0..steps {
                after(u, 40 + i * 54, move |u| {
                    mark("wheel-in", Duration::ZERO);
                    wheel(u, p, delta);
                });
            }
            after(u, 1150 + steps * 54, move |u| {
                until(u, 100, ready, move |u| {
                    let cell = u
                        .get_wall_cells()
                        .row_data(u.get_wall_highlight() as usize)
                        .unwrap();
                    assert_eq!(cell.id, id, "the zoom target moved");
                    assert!(cell.art.size().width >= first, "zoom lost resolution");
                    mark(
                        "zoom-done",
                        Duration::from_micros(cell.art.size().width.into()),
                    );
                    if round < 2 {
                        zoom_round(u, round + 1);
                    } else {
                        report();
                        complete();
                    }
                });
            });
        });
    });
}

pub(super) fn pan(u: &Studio) {
    for (start, tag) in [(0, "pan"), (4000, "dense")] {
        after(u, start, move |u| {
            mark(tag, Duration::ZERO);
            press(u, pos(u, 0.5, 0.45));
        });
        for i in 1..=500 {
            after(u, start + i * 5, move |u| {
                let t = i as f32 * std::f32::consts::TAU / 500.;
                point(
                    u,
                    pos(u, 0.5 + 0.42 * (t * 2.).sin(), 0.45 + 0.28 * t.sin()),
                );
            });
        }
        after(u, start + 2510, |u| {
            release(u, pos(u, 0.5, 0.45));
            mark("end", Duration::ZERO);
        });
    }
    after(u, 2820, |u| {
        mark("zoom", Duration::ZERO);
        for _ in 0..2 {
            wheel(u, pos(u, 0.6, 0.5), -1000.);
        }
    });
    after(u, 3500, |_| mark("zoom-end", Duration::ZERO));
    after(u, 7380, |_| {
        report();
        complete();
    });
}
