//! Optional real-window probes. Only compiled with --features view-tests.
//! Caller supplies a temporary SIDEB_HOME with a muted, local queue.
use super::*;
use std::{io::Write, process::Stdio, rc::Rc, time::Instant};
thread_local! {static COST:RefCell<Vec<(Instant,Duration)>>=const{RefCell::new(Vec::new())};}
pub fn record(cost: Duration) {
    COST.with_borrow_mut(|v| v.push((Instant::now(), cost)))
}
fn report() {
    COST.with_borrow(|v| {
        let mut f = std::fs::File::create(home().join("frames.csv")).unwrap();
        for (t, cost) in v {
            writeln!(f, "{},{}", (*t - v[0].0).as_micros(), cost.as_micros()).unwrap()
        }
    })
}
fn shot(u: &Studio, name: &str) {
    let s = u.window().take_snapshot().unwrap();
    image::save_buffer(
        home().join(format!("{name}.png")),
        s.as_bytes(),
        s.width(),
        s.height(),
        image::ColorType::Rgba8,
    )
    .unwrap();
}
fn after(u: &Studio, ms: u64, f: impl FnOnce(&Studio) + 'static) {
    let w = u.as_weak();
    Timer::single_shot(Duration::from_millis(ms), move || {
        if let Some(u) = w.upgrade() {
            f(&u)
        }
    })
}
const MOVIE_FRAMES: u64 = 510;
fn movie(u: &Studio) {
    let size = u.window().size();
    let (send, receive) = std::sync::mpsc::sync_channel::<SharedPixelBuffer<slint::Rgba8Pixel>>(8);
    let worker = std::thread::spawn(move || {
        let mut ff = side_b::platform::command("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                &format!("{}x{}", size.width, size.height),
                "-r",
                "30",
                "-i",
                "-",
                "-an",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "16",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(home().join("film.mp4"))
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let input = ff.stdin.as_mut().unwrap();
        for frame in receive.iter().take(MOVIE_FRAMES as usize) {
            input.write_all(frame.as_bytes()).unwrap();
        }
        assert!(ff.wait().unwrap().success());
    });
    let worker = Rc::new(RefCell::new(Some(worker)));
    for frame in 0..MOVIE_FRAMES {
        let tx = send.clone();
        let job = worker.clone();
        after(u, 1100 + frame * 1000 / 30, move |u| {
            match frame {
                0 => dispatch(u, "listen", 0),
                20 => dispatch(u, "toggle", 0),
                166 => {
                    u.invoke_reader("move".into(), 470.);
                    u.invoke_reader("scroll".into(), -210.)
                }
                202 => u.invoke_reader("reset".into(), 0.),
                237 => {
                    u.invoke_frost();
                    u.set_song_menu(true)
                }
                270 => u.set_song_menu(false),
                282 => u.set_show_words(false),
                316 => u.set_show_words(true),
                350 | 417 => dispatch(u, "panel", 0),
                448 => dispatch(u, "toggle", 0),
                483 => dispatch(u, "listen", 0),
                _ => {}
            }
            let s = u.window().take_snapshot().unwrap();
            tx.send(s).unwrap();
            if frame + 1 == MOVIE_FRAMES {
                job.borrow_mut().take().unwrap().join().unwrap();
                report();
                let _ = slint::quit_event_loop();
            }
        });
    }
}
pub fn start(u: &Studio) {
    // No console in the Windows GUI build. Report failures to this probe's
    // isolated home instead of waiting for a native panic dialog.
    let log = home().join("view-error.txt");
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&log, info.to_string());
        std::process::exit(101);
    }));
    let mode = std::env::var("SIDEB_PROBE").unwrap_or_default();
    let w = std::env::var("SIDEB_W")
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(1280u32);
    let h = std::env::var("SIDEB_H")
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(960u32);
    assert!((930..=5120).contains(&w) && (610..=2880).contains(&h));
    APP.with_borrow_mut(|a| {
        assert!(a.d.current().is_some());
        a.d.volume(0.);
    });
    u.window().set_size(slint::PhysicalSize::new(w, h));
    if mode == "search" {
        after(u, 150, |u| dispatch(u, "scan", 0));
        fn search_ready(u: &Studio, left: usize) {
            if APP.with_borrow(|a| a.scanning) {
                assert!(left > 0, "library scan timed out");
                after(u, 100, move |u| search_ready(u, left - 1));
                return;
            }
            dispatch(u, "nav", 8);
            after(u, 480, |u| {
                assert_eq!(u.get_page(), 13);
                shot(u, "search");
                u.set_query("has:lyrics".into());
                u.invoke_named("search".into(), "has:lyrics".into());
            });
            after(u, 1020, |u| {
                assert!(u.get_songs().row_count() > 0 && u.get_songs().row_data(0).unwrap().words);
                APP.with_borrow(|a| assert!(a.d.view.contains(&a.d.current().unwrap())));
                shot(u, "indexed");
                dispatch(u, "listen", 0);
            });
            after(u, 1960, |u| {
                assert!(u.get_has_lyrics());
                shot(u, "local");
                dispatch(u, "listen", 0);
            });
            after(u, 2650, |u| {
                assert_eq!(u.get_page(), 1);
                dispatch(u, "panel", 0);
            });
            after(u, 3210, |u| {
                assert!(u.get_panel() && u.get_queue_glass().size().width > 0);
                shot(u, "queue");
                report();
                let _ = slint::quit_event_loop();
            });
        }
        after(u, 450, |u| search_ready(u, 180));
        return;
    }
    if mode == "film" {
        after(u, 500, movie);
        return;
    }
    after(u, 720, |u| dispatch(u, "listen", 0));
    after(u, 1300, |u| dispatch(u, "toggle", 0));
    if mode == "ink" {
        for (ms, name) in [
            (1580, "start"),
            (2460, "middle"),
            (3480, "end"),
            (4530, "wind"),
            (5220, "street"),
            (6100, "breeze"),
        ] {
            after(u, ms, move |u| {
                assert!(u.get_has_lyrics() && u.get_playing());
                shot(u, name);
            });
        }
        after(u, 6600, |_| {
            report();
            let _ = slint::quit_event_loop();
        });
        return;
    }
    if mode == "voices" {
        after(u, 2200, |u| {
            assert!(u.get_has_translation());
            APP.with_borrow(|a| {
                let t = a.d.playback_time();
                assert_eq!(
                    a.d.sheet
                        .cues
                        .iter()
                        .filter(|c| c.start <= t && t < c.end)
                        .count(),
                    2
                );
            });
            shot(u, "duet");
            dispatch(u, "toggle", 0);
            dispatch(u, "translation", 0);
        });
        after(u, 2640, |u| {
            assert!(!u.get_translation());
            shot(u, "solo");
            dispatch(u, "seek", 61);
        });
        after(u, 3480, |u| {
            APP.with_borrow(|a| {
                assert!(a.d.sheet.cues[a.d.sheet.active(a.d.playback_time())].dots);
            });
            shot(u, "interlude");
            dispatch(u, "seek", 0);
        });
        after(u, 4120, |u| {
            shot(u, "intro");
            report();
            let _ = slint::quit_event_loop();
        });
        return;
    }
    if mode == "stress" {
        // A real track remains in the middle of a large queue. Scrolling must not
        // expand the entire Slint model, write files, change tracks or seek.
        after(u, 1900, |u| {
            APP.with_borrow_mut(|a| {
                let id = a.d.current().unwrap();
                a.d.s.queue = (0..100_000).map(|k| k % a.d.tracks.len()).collect();
                a.d.s.cursor = 48_536;
                a.d.s.queue[a.d.s.cursor] = id;
            });
            dispatch(u, "panel", 0);
        });
        after(u, 2460, |u| {
            assert!(u.get_queue_y() < -2_000_000.);
            assert!(
                u.get_queue_first() <= 48_536
                    && u.get_queue_first() + u.get_upcoming().row_count() as i32 > 48_536
            );
            assert!(u.get_upcoming().row_count() <= 80);
            shot(u, "current");
            u.set_queue_y(-58. * 99_733.);
            u.invoke_queue_window();
        });
        after(u, 2980, |u| {
            assert!(
                u.get_queue_first() <= 99_733
                    && u.get_queue_first() + u.get_upcoming().row_count() as i32 > 99_733
            );
            assert_eq!(u.get_cursor(), 48_536);
            assert!(u.get_playing());
            shot(u, "tail");
            u.set_queue_y(0.);
            u.invoke_queue_window();
        });
        after(u, 3420, |u| {
            assert_eq!(u.get_queue_first(), 0);
            assert_eq!(u.get_cursor(), 48_536);
            dispatch(u, "panel", 0);
            dispatch(u, "toggle", 0);
            let original = APP.with_borrow(|a| a.d.playback_time());
            u.invoke_reader("scroll".into(), -184.);
            APP.with_borrow(|a| assert_eq!(original, a.d.playback_time()));
            dispatch(u, "delay", 100);
            dispatch(u, "verse", 3);
            APP.with_borrow(|a| {
                assert!((a.d.playback_time() - a.d.sheet.cues[3].start + 0.1).abs() < 0.01);
                assert!(!a.d.playing());
            });
            dispatch(u, "zoom", 1);
            dispatch(u, "translation", 0);
            dispatch(u, "crisp", 0);
            dispatch(u, "motion", 0);
        });
        after(u, 4030, |u| {
            assert_eq!(u.get_zoom(), 1);
            assert!(u.get_crisp() && u.get_still() && !u.get_translation());
            shot(u, "accessibility");
            let loaded = Deck::new();
            assert!(loaded.s.clear_lyrics && loaded.s.still && loaded.s.hide_translation);
            assert_eq!(loaded.s.lyric_zoom, 1);
            assert_eq!(loaded.s.lyric_offset, 100);
            report();
            let _ = slint::quit_event_loop();
        });
        return;
    }
    if mode == "perf" {
        after(u, 7100, |u| {
            assert!(u.get_playing());
            dispatch(u, "toggle", 0);
        });
        after(u, 9500, |_| {
            report();
            let _ = slint::quit_event_loop();
        });
        return;
    }
    after(u, 2200, |u| {
        assert!(u.get_playing() && u.get_has_lyrics());
        assert!(u.get_caption().size().width > 0);
        shot(u, "active");
    });
    after(u, 2690, |u| {
        u.invoke_frost();
        u.set_song_menu(true);
    });
    after(u, 3070, |u| {
        shot(u, "menu");
        u.set_song_menu(false);
    });
    after(u, 3530, |u| {
        u.invoke_reader("scroll".into(), -210.);
        u.invoke_reader("move".into(), 371.);
    });
    after(u, 3970, |u| {
        shot(u, "reading");
        u.invoke_reader("leave".into(), 0.);
    });
    after(u, 4400, |u| {
        dispatch(u, "toggle", 0);
        dispatch(u, "seek", 52);
        dispatch(u, "panel", 0);
    });
    after(u, 4880, |u| {
        assert!(u.get_panel() && u.get_queue_glass().size().width > 0);
        shot(u, "queue");
        dispatch(u, "panel", 0);
    });
    after(u, 5320, |u| {
        assert!(!u.get_playing());
        shot(u, "paused");
        u.set_show_words(false);
    });
    after(u, 5940, |u| {
        shot(u, "single");
        u.set_show_words(true);
        dispatch(u, "toggle", 0);
    });
    after(u, 6330, |u| {
        dispatch(u, "next", 1);
    });
    after(u, 7530, |u| {
        shot(u, "changed");
        dispatch(u, "listen", 0);
        assert_eq!(u.get_page(), 12);
    });
    after(u, 8170, |u| {
        assert!(u.get_playing());
        fn after_return(u: &Studio, attempts: usize) {
            if u.get_retreat() >= 0.001 && attempts > 0 {
                after(u, 35, move |u| after_return(u, attempts - 1));
                return;
            }
            assert!(u.get_retreat() < 0.001, "return transition did not settle");
            report();
            let _ = slint::quit_event_loop();
        }
        after_return(u, 24);
    });
}

pub fn handoff(u: &Studio) {
    after(u, 2400, |u| {
        APP.with_borrow(|a| {
            assert!(a.d.playing(), "{}", a.d.error);
            let t = a.d.playback_time();
            let incoming = Playback::read(&home().join("frontend.json"));
            assert!(t > incoming.seconds);
            assert_eq!(a.d.tracks[a.d.current().unwrap()].path, incoming.track);
            assert_eq!(a.d.s.volume, 0.);
            std::fs::write(home().join("frontend-result"), format!("{t:.3}")).unwrap();
        });
        shot(u, "frontend");
        u.invoke_action("quit".into(), 0);
    });
}
