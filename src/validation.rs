//! Optional real-window probes. Only compiled with --features view-tests.
//! Use an isolated SIDEB_HOME. The provider probe plays public test audio.
mod appearance;
mod artwork;
mod composition;
mod disconnect;
mod folders;
mod lyrics_controls;
mod material;
mod native_panel;
mod panes;
mod provider;
mod resize;
mod storefront;
mod targets;
mod wall;
mod window;
use super::*;
use std::{io::Write, process::Stdio, rc::Rc, time::Instant};
thread_local! {static COST:RefCell<Vec<(Instant,Duration)>>=const{RefCell::new(Vec::new())};}
pub fn record(cost: Duration) {
    COST.with_borrow_mut(|v| v.push((Instant::now(), cost)))
}
thread_local! {
    static CLOCK:Instant = Instant::now();
    static DRAWS:RefCell<Vec<(u64, &'static str, u64)>> = const { RefCell::new(Vec::new()) };
}
fn mark(label: &'static str, cost: Duration) {
    CLOCK.with(|c| {
        DRAWS.with_borrow_mut(|v| {
            v.push((
                c.elapsed().as_micros() as u64,
                label,
                cost.as_micros() as u64,
            ))
        })
    })
}
pub fn draw(cost: Duration) {
    mark("draw", cost)
}
thread_local! { static LAYERS:RefCell<Vec<(u64,&'static str,u64)>>=const{RefCell::new(Vec::new())}; }
pub fn layer(name: &'static str, cost: Duration) {
    CLOCK.with(|c| {
        LAYERS.with_borrow_mut(|v| {
            v.push((
                c.elapsed().as_micros() as u64,
                name,
                cost.as_micros() as u64,
            ))
        })
    });
}
thread_local! { static TILES:RefCell<Vec<(u64,usize)>>=const{RefCell::new(Vec::new())}; }
// This code is entirely absent from ordinary builds. With a desktop
// benchmark running, tag just one source texel instead of an extra layer.
#[cfg(windows)]
pub fn pixel(p: &mut SharedPixelBuffer<slint::Rgba8Pixel>) {
    static METER: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*METER.get_or_init(|| {
        std::env::var_os("SIDEB_DESKTOP_METER").is_some()
            && std::env::args().any(|a| a == "--view-test")
    }) {
        return;
    }
    TILES.with_borrow_mut(|v| {
        let i = v.len();
        let code = |x| 64 + ((x & 15) * 8) as u8;
        p.make_mut_slice()[0] = slint::Rgba8Pixel {
            r: code(i),
            g: code(i >> 4),
            b: code(i >> 8),
            a: 255,
        };
        CLOCK.with(|c| v.push((c.elapsed().as_micros() as u64, i)));
    })
}
fn report() {
    TILES.with_borrow(|v| {
        if !v.is_empty() {
            let mut f = std::fs::File::create(home().join("tiles.csv")).unwrap();
            for (t, k) in v {
                writeln!(f, "{t},{k}").unwrap();
            }
        }
    });
    LAYERS.with_borrow(|v| {
        let mut f = std::fs::File::create(home().join("layers.csv")).unwrap();
        for (t, k, c) in v {
            writeln!(f, "{t},{k},{c}").unwrap();
        }
    });
    DRAWS.with_borrow(|v| {
        let mut f = std::fs::File::create(home().join("draws.csv")).unwrap();
        for (t, k, c) in v {
            writeln!(f, "{t},{k},{c}").unwrap();
        }
    });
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
#[cfg(windows)]
mod recorder;
const BAR_SECONDS: u64 = 6;
const MOVIE_FRAMES: u64 = 510 + BAR_SECONDS * 30;
fn movie(u: &Studio) {
    #[cfg(windows)]
    if std::env::var_os("SIDEB_GPU_PREVIEW").is_some() {
        recorder::start(u);
        return;
    }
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
            if let Some(frame) = frame.checked_sub(BAR_SECONDS * 30) {
                movie_action(u, frame);
            } else {
                material::preview_bar(u, frame, 30);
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
fn movie_action(u: &Studio, frame: u64) {
    match frame {
        0 => dispatch(u, "listen", 0),
        20 => dispatch(u, "toggle", 0),
        166 => {
            u.invoke_reader("move".into(), 470.);
            u.invoke_reader("scroll".into(), -210.)
        }
        202 => u.invoke_reader("reset".into(), 0.),
        237 => u.set_song_menu(true),
        270 => u.set_song_menu(false),
        282 => u.set_show_words(false),
        316 => u.set_show_words(true),
        350 | 417 => dispatch(u, "panel", 0),
        448 => dispatch(u, "toggle", 0),
        483 => dispatch(u, "listen", 0),
        _ => {}
    }
}
fn complete() {
    std::fs::write(home().join("success"), "ok").unwrap();
    let _ = slint::quit_event_loop();
}
fn until(
    u: &Studio,
    n: usize,
    condition: impl Fn(&Studio) -> bool + 'static,
    done: impl FnOnce(&Studio) + 'static,
) {
    if condition(u) {
        done(u);
        return;
    }
    assert!(n > 0, "condition timed out: {}", u.get_status());
    after(u, 50, move |u| until(u, n - 1, condition, done))
}
fn indexed(u: &Studio) -> bool {
    !u.get_installing() && APP.with_borrow(|a| !a.scanning)
}
fn load_root(u: &Studio, observe: bool) {
    APP.with_borrow_mut(|a| {
        a.d.s.roots = vec![std::env::var("SIDEB_TEST_LIBRARY").unwrap()];
        if observe {
            watch(u, a);
        }
        rescan(u, a);
    })
}
fn install_next(u: &Studio, modules: &'static [&'static str]) {
    if let Some((&id, rest)) = modules.split_first() {
        u.invoke_manage("get".into(), id.into(), "".into());
        until(u, 150, indexed, move |u| {
            assert!(
                plugins::current()
                    .iter()
                    .any(|p| p.info.id == id && p.active()),
                "{id}: {}",
                u.get_status()
            );
            install_next(u, rest)
        });
        return;
    }
    assert!(u.get_can_read() && u.get_widgets_side().row_count() == 1);
    u.invoke_manage("access".into(), "lrclib".into(), "".into());
    assert_eq!(u.get_domains().row_count(), 1);
    assert!(!u.get_domains().row_data(0).unwrap().allowed);
    after(u, 400, |u| {
        shot(u, "permissions");
        u.set_inspector("".into());
        shot(u, "installed");
        load_root(u, false);
        until(u, 500, indexed, |u| {
            dispatch(u, "nav", 3);
            let expected: usize = std::env::var("SIDEB_NCM_COUNT").unwrap().parse().unwrap();
            let pos = APP.with_borrow(|a| {
                assert_eq!(
                    a.d.view
                        .iter()
                        .filter(|&&i| a.d.tracks[i].path.to_lowercase().ends_with(".ncm"))
                        .count(),
                    expected
                );
                a.d.view
                    .iter()
                    .position(|&i| {
                        if expected == 0 {
                            a.d.tracks[i].path.ends_with("Test 夜行.wav")
                        } else {
                            a.d.tracks[i].title.to_lowercase().contains("your reality")
                        }
                    })
                    .unwrap_or(0)
            });
            assert!(u.get_songs().row_count() > 0);
            after(u, 520, move |u| {
                shot(u, "library");
                dispatch(u, "play", pos as i32);
                dispatch(u, "listen", 0);
                until(
                    u,
                    200,
                    |u| u.get_playing() && !u.get_matching(),
                    move |u| {
                        APP.with_borrow(|a| {
                            assert_eq!(a.d.s.volume, 0.);
                            if expected == 0 {
                                assert!(a.d.sheet.bilingual() && !a.d.sheet.plain);
                                assert_eq!(a.d.sheet.cues.len(), 2);
                            }
                        });
                        u.invoke_widget("player".into(), "".into());
                        until(
                            u,
                            120,
                            |u| u.get_widget_rows().row_count() > 0,
                            |u| {
                                assert!(u.get_playing() && u.get_widget_actions().row_count() > 0);
                                after(u, 460, |u| {
                                    shot(u, "inspector");
                                    u.set_widget_key("".into());
                                    dispatch(u, "toggle", 0);
                                    dispatch(u, "listen", 0);
                                    u.invoke_widget("settings".into(), "".into());
                                    until(
                                        u,
                                        100,
                                        |u| u.get_widget_rows().row_count() == 3,
                                        |u| {
                                            u.invoke_choose_widget(0);
                                            assert_eq!(u.get_page(), 1);
                                            u.invoke_manage(
                                                "off".into(),
                                                "track-inspector".into(),
                                                "".into(),
                                            );
                                            until(u, 100, indexed, |u| {
                                                assert_eq!(u.get_widgets_side().row_count(), 0);
                                                assert!(
                                                    !u.get_widgets_player()
                                                        && !u.get_widgets_track()
                                                        && !u.get_widgets_settings()
                                                );
                                                assert!(u.get_songs().row_count() > 0);
                                                complete()
                                            })
                                        },
                                    )
                                })
                            },
                        )
                    },
                )
            })
        })
    });
}
fn library(u: &Studio, mode: &str) -> bool {
    match mode {
        "startup" => {
            u.window().take_snapshot().unwrap();
            std::fs::write(home().join("first"), "ok").unwrap();
            until(u, 600, indexed, |u| {
                u.window().take_snapshot().unwrap();
                let n = APP.with_borrow(|a| a.d.view.len());
                std::fs::write(home().join("loaded"), n.to_string()).unwrap();
                until(
                    u,
                    600,
                    |_| APP.with_borrow(|a| a.shelf.art_ready()),
                    |u| {
                        std::fs::write(home().join("settled"), "1").unwrap();
                        after(u, 2400, |_| complete())
                    },
                );
            })
        }
        "empty" => {
            assert!(plugins::current().is_empty() && !u.get_can_read());
            after(u, 450, |u| {
                shot(u, "empty");
                dispatch(u, "page", 15);
                until(u, 150, indexed, |u| {
                    assert_eq!(u.get_addons().row_count(), 3);
                    after(u, 420, |u| {
                        shot(u, "plugins");
                        assert!(plugins::current().is_empty());
                        complete()
                    })
                })
            })
        }
        "large" => {
            let n = 100_000;
            APP.with_borrow_mut(|a| {
                a.d.tracks = (0..n)
                    .map(|i| media::Track {
                        path: format!("test-{i}.wav"),
                        title: format!("歌曲 {i:06}"),
                        artist: "实验".into(),
                        album: "离线曲库".into(),
                        ..Default::default()
                    })
                    .collect();
                a.d.refresh();
            });
            dispatch(u, "nav", 3);
            assert_eq!(u.get_songs().row_count(), 60);
            dispatch(u, "chunk", 1666);
            assert_eq!(u.get_songs().row_count(), 40);
            after(u, 380, |u| {
                shot(u, "tail");
                u.set_query("099999".into());
                u.invoke_named("search".into(), "099999".into());
                assert_eq!(u.get_songs().row_count(), 1);
                complete()
            })
        }
        "watch" => {
            load_root(u, true);
            until(u, 200, indexed, |u| {
                let count = APP.with_borrow(|a| a.d.view.len());
                assert!(count >= 6);
                std::fs::write(home().join("ready"), "ok").unwrap();
                until(
                    u,
                    130,
                    move |u| indexed(u) && APP.with_borrow(|a| a.d.view.len() == count + 1),
                    move |u| {
                        std::fs::write(home().join("added"), "ok").unwrap();
                        until(
                            u,
                            130,
                            move |u| {
                                indexed(u)
                                    && APP.with_borrow(|a| {
                                        a.d.view.len() == count
                                            && a.d.tracks.iter().any(|t| {
                                                t.offline && t.path.ends_with("自动刷新.wav")
                                            })
                                    })
                            },
                            |_| complete(),
                        )
                    },
                )
            })
        }
        "install" => {
            dispatch(u, "page", 15);
            until(u, 200, indexed, |u| {
                install_next(
                    u,
                    &[
                        "lyrics",
                        "translation",
                        "cloudmusic",
                        "ncm",
                        "javascript",
                        "lrclib",
                        "track-inspector",
                    ],
                )
            });
        }
        _ => return false,
    }
    true
}

pub fn start(u: &Studio) {
    if std::env::var("SIDEB_PROBE").as_deref() == Ok("startup") {
        after(u, 1, |u| {
            library(u, "startup");
        });
        return;
    }
    // Arm after the event loop establishes its time base. GPU creation can
    // otherwise consume several pre-scheduled test steps before the first draw.
    after(u, 1, |u| after(u, 80, scenario));
}
fn scenario(u: &Studio) {
    // No console in the Windows GUI build. Report failures to this probe's
    // isolated home instead of waiting for a native panic dialog.
    let log = home().join("view-error.txt");
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&log, info.to_string());
        std::process::exit(101);
    }));
    let mode = std::env::var("SIDEB_PROBE").unwrap_or_default();
    mark("begin", Duration::ZERO);
    after(u, 540, |u| {
        std::fs::write(home().join("refresh.csv"), u.get_display_hz().to_string()).unwrap();
        let size = u.window().size();
        std::fs::write(
            home().join("viewport.csv"),
            format!("{},{}", size.width, size.height),
        )
        .unwrap();
    });
    let w = std::env::var("SIDEB_W")
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(1280u32);
    let h = std::env::var("SIDEB_H")
        .ok()
        .and_then(|x| x.parse().ok())
        .unwrap_or(960u32);
    assert!((930..=5120).contains(&w) && (610..=2880).contains(&h));
    u.window().set_size(slint::PhysicalSize::new(w, h));
    if mode == "lyrics-controls" {
        after(u, 450, lyrics_controls::run);
        return;
    }
    if mode == "artwork" || mode == "artwork-drag" {
        artwork::start(u, mode == "artwork-drag");
        return;
    }
    if matches!(
        mode.as_str(),
        "wall" | "wall-film" | "wall-pan" | "wall-lifecycle" | "wall-hover" | "wall-zoom"
    ) {
        after(u, 450, wall::run);
        return;
    }
    if mode == "disconnect" {
        disconnect::run(u);
        return;
    }
    if mode == "resize" {
        after(u, 450, resize::run);
        return;
    }
    if mode == "targets" {
        after(u, 450, targets::run);
        return;
    }
    if mode == "visible" {
        after(u, 850, appearance::scroll_many);
        return;
    }
    if mode == "appearance" {
        after(u, 450, appearance::run);
        return;
    }
    if mode == "storefront" {
        after(u, 950, storefront::run);
        return;
    }
    if mode == "composition" {
        after(u, 2050, composition::run);
        return;
    }
    if mode == "mounted-directory" {
        after(u, 350, provider::directory);
        return;
    }
    if mode == "native-panel" {
        after(u, 1850, native_panel::run);
        return;
    }
    if mode == "provider" {
        after(u, 300, provider::run);
        return;
    }
    APP.with_borrow_mut(|a| a.d.volume(0.));
    #[cfg(windows)]
    if std::env::var_os("SIDEB_DESKTOP_METER").is_some() {
        use slint::winit_030::{WinitWindowAccessor, winit::window::WindowLevel};
        u.window().set_position(slint::PhysicalPosition::new(0, 0));
        // No other window may obscure the pixel used to verify composition.
        // Set the level only on our short-lived, instrumented child.
        u.window()
            .with_winit_window(|w| w.set_window_level(WindowLevel::AlwaysOnTop));
    }
    if matches!(mode.as_str(), "drag" | "drag-mini") {
        window::manual_drag(u, mode == "drag-mini");
        return;
    }
    if matches!(mode.as_str(), "folders" | "manual-folders") {
        folders::run(u, mode == "manual-folders");
        return;
    }
    if mode == "hover" {
        after(u, 350, material::hover);
        return;
    }
    if mode == "updates" {
        after(u, 500, |u| {
            dispatch(u, "page", 5);
            u.invoke_check_update();
            assert!(u.get_checking_update());
            until(
                u,
                400,
                |u| !u.get_checking_update(),
                |u| {
                    assert!(
                        !u.get_update_message().contains("失败"),
                        "{}",
                        u.get_update_message()
                    );
                    after(u, 200, |u| {
                        shot(u, "updates");
                        complete()
                    })
                },
            )
        });
        return;
    }
    if mode == "market" {
        after(u, 500, |u| {
            dispatch(u, "page", 15);
            until(u, 200, indexed, |u| {
                u.invoke_manage("market".into(), "".into(), "".into());
                until(u, 1050, indexed, |u| {
                    assert!(u.get_addons().row_count() >= 8, "{}", u.get_addon_notice());
                    assert_eq!(
                        u.invoke_filter_addons(u.get_addons(), "nCm".into(), 1)
                            .row_count(),
                        1
                    );
                    assert_eq!(
                        u.invoke_filter_addons(u.get_addons(), "nCm".into(), 2)
                            .row_count(),
                        0
                    );
                    after(u, 600, |u| {
                        shot(u, "market");
                        if std::env::var_os("SIDEB_VIEW_END").is_some() {
                            u.window().dispatch_event(
                                slint::platform::WindowEvent::PointerScrolled {
                                    position: slint::LogicalPosition::new(530., 330.),
                                    delta_x: 0.,
                                    delta_y: -1800.,
                                },
                            );
                            after(u, 500, |u| {
                                shot(u, "market-end");
                                complete()
                            });
                        } else if let Ok(xy) = std::env::var("SIDEB_VIEW_POINT") {
                            let (x, y) = xy.split_once(',').unwrap();
                            folders::click(u, x.parse().unwrap(), y.parse().unwrap());
                            after(u, 400, |u| {
                                shot(u, "market-detail");
                                complete()
                            })
                        } else {
                            complete()
                        }
                    });
                })
            })
        });
        return;
    }
    if mode == "settings" {
        after(u, 410, panes::run);
        return;
    }
    if mode == "material" {
        after(u, 300, material::run);
        return;
    }
    if mode == "chrome" {
        window::run(u);
        return;
    }
    if library(u, &mode) {
        return;
    }
    APP.with_borrow(|a| assert!(a.d.current().is_some()));
    std::fs::write(home().join("testing"), "1").unwrap();
    if std::env::var_os("SIDEB_TEST_FULLSCREEN").is_some() {
        u.window().set_fullscreen(true);
    }
    if mode == "modes" {
        fn image(u: &Studio) -> Vec<u8> {
            u.get_field()
                .to_rgba8()
                .unwrap()
                .as_bytes()
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|px| px[..3].iter().copied())
                .collect::<Vec<_>>()
        }
        after(u, 180, |u| dispatch(u, "listen", 0));
        after(u, 750, |u| dispatch(u, "toggle", 0));
        after(u, 1580, |u| {
            assert_eq!(u.get_flow(), 0);
            assert!(u.get_playing());
            dispatch(u, "flow", -2);
            after(u, 1410, |u| {
                let a = image(u);
                let t = APP.with_borrow(|v| v.d.playback_time());
                assert_eq!(u.get_flow(), -2);
                after(u, 410, move |u| {
                    assert!(a == image(u), "static background changed");
                    APP.with_borrow(|v| assert!(v.d.playback_time() > t + 0.15));
                    dispatch(u, "flow", -1);
                    after(u, 615, move |u| {
                        assert_eq!(u.get_flow(), -1);
                        let b = image(u);
                        assert!(a != b, "gentle background did not resume");
                        dispatch(u, "flow", 1);
                        after(u, 610, move |u| {
                            assert_eq!(u.get_flow(), 1);
                            assert!(b != image(u), "lively background did not move");
                            dispatch(u, "toggle", 0);
                            after(u, 1400, |u| {
                                let c = image(u);
                                after(u, 330, move |u| {
                                    assert!(!u.get_playing());
                                    assert!(c == image(u), "background did not settle on pause");
                                    assert_eq!(Deck::new().s.flow, 1);
                                    report();
                                    let _ = slint::quit_event_loop();
                                })
                            })
                        })
                    })
                })
            });
        });
        return;
    }
    if mode == "flow" {
        after(u, 230, |u| dispatch(u, "listen", 0));
        after(u, 960, |u| dispatch(u, "toggle", 0));
        for (ms, name) in [
            (1300, "entry"),
            (3560, "drift"),
            (5820, "flow"),
            (7900, "glide"),
        ] {
            after(u, ms, move |u| {
                assert!(u.get_playing() && u.get_field().size().width > 0);
                shot(u, name)
            })
        }
        after(u, 8360, |u| dispatch(u, "toggle", 0));
        after(u, 9600, |u| {
            shot(u, "still");
            report();
            let _ = slint::quit_event_loop();
        });
        return;
    }
    if mode == "bar" {
        // Replay the glass demo at the window refresh rate without readback
        // or video encoding. Keep pointer, wheel and idle intervals separate.
        after(u, 600, |u| {
            let hz = u.get_display_hz().clamp(60, 360) as u64;
            for (ms, label) in [(430, "reflection"), (3360, "grid_down"), (4660, "grid_up")] {
                after(u, ms, move |_| mark(label, Duration::ZERO));
            }
            for n in 0..BAR_SECONDS * hz {
                after(u, (n * 1000 + hz / 2) / hz, move |u| {
                    let t = Instant::now();
                    material::preview_bar(u, n, hz);
                    mark("handler", t.elapsed());
                });
            }
            after(u, 4520, |u| {
                std::fs::write(
                    home().join("home-shift.csv"),
                    u.get_home_scroll().to_string(),
                )
                .unwrap();
            });
            after(u, BAR_SECONDS * 1000 + 350, |_| {
                report();
                let _ = slint::quit_event_loop();
            });
        });
        return;
    }
    if mode == "smooth" {
        // No captures during timing. Record completed renderer callbacks and dispatch costs separately.
        for (ms, key, n, label) in [
            (650, "nav", 3, "songs"),
            (1250, "nav", 2, "albums"),
            (1870, "nav", 3, "songs2"),
            (2500, "scroll", 1, "scroll"),
            (3990, "listen", 0, "open"),
            (4680, "toggle", 0, "play"),
            (5880, "panel", 0, "queue"),
            (6660, "panel", 0, "dismiss"),
            (7360, "menu", 1, "menu"),
            (8120, "menu", 0, "close_menu"),
            (8760, "listen", 0, "return"),
            (9420, "listen", 0, "reopen"),
            (10100, "listen", 0, "back"),
        ] {
            after(u, ms, move |u| {
                mark(label, Duration::ZERO);
                let now = Instant::now();
                match key {
                    "scroll" => u.set_probe_scroll(1.),
                    "menu" => {
                        u.set_song_menu(n > 0);
                    }
                    _ => dispatch(u, key, n),
                }
                mark("handler", now.elapsed());
            });
        }
        after(u, 10980, |u| {
            assert!(u.get_playing());
            assert_eq!(u.get_page(), 1);
            report();
            let _ = slint::quit_event_loop();
        });
        return;
    }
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
                assert!(u.get_panel() && u.get_upcoming().row_count() > 0);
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
            // The TTML fixture has an 11.0–19.3 s interlude. Its clock is
            // absolute even though the transport takes thousandths of whatever
            // local audio file the probe is using.
            let seconds = u.get_duration_s();
            assert!(seconds > 15., "voices needs at least 15 s of audio");
            dispatch(u, "seek", (15_000. / seconds).round() as i32);
        });
        after(u, 3480, |u| {
            APP.with_borrow(|a| {
                let t = a.d.playback_time();
                assert!((11.0..19.3).contains(&t), "interlude seek at {t}");
                assert!(a.d.sheet.cues[a.d.sheet.active(t)].dots);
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
                    && u.get_queue_first() + u.get_upcoming().row_count() as i32 > 99_733,
                "offset {}, first {}, count {}, panel {}",
                u.get_queue_y(),
                u.get_queue_first(),
                u.get_upcoming().row_count(),
                u.get_panel()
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
        let extra = if std::env::var_os("SIDEB_QA_LONG").is_some() {
            8800
        } else {
            0
        };
        after(u, 7100 + extra, |u| {
            assert!(u.get_playing());
            dispatch(u, "toggle", 0);
        });
        after(u, 9500 + extra, |_| {
            report();
            let _ = slint::quit_event_loop();
        });
        return;
    }
    after(u, 2200, |u| {
        assert!(u.get_playing() && u.get_has_lyrics());
        assert!(u.get_verses().row_count() > 0);
        shot(u, "active");
    });
    after(u, 2690, |u| {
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
        assert!(u.get_panel() && u.get_upcoming().row_count() > 0);
        shot(u, "queue");
        dispatch(u, "panel", 0);
    });
    after(u, 5320, |u| {
        assert!(!u.get_playing());
        shot(u, "paused");
        // The right end stays fixed through collapse / expansion, including
        // in the smallest window. Exercise the live rail only while paused.
        let size = u.window().size().to_logical(u.window().scale_factor());
        let x = size.width;
        let y = 33.;
        assert!(u.get_volume_menu());
        folders::click(u, x - 126., y);
        assert!((u.get_volume() - 0.5).abs() < 0.02);
        shot(u, "volume");
        dispatch(u, "volume", 0);
        folders::click(u, x - 37., y);
        assert!(!u.get_volume_menu());
        after(u, 285, move |u| {
            shot(u, "volume-compact");
            folders::click(u, x - 37., y);
            assert!(u.get_volume_menu() && u.get_volume() == 0.);
        });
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
            if u.get_expansion() >= 0.001 && attempts > 0 {
                after(u, 35, move |u| after_return(u, attempts - 1));
                return;
            }
            assert!(
                u.get_expansion() < 0.001,
                "return transition did not settle"
            );
            report();
            let _ = slint::quit_event_loop();
        }
        after_return(u, 24);
    });
}
