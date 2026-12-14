//! Isolated native-window probes, excluded from release builds.
use super::*;
use slint::Model;
use std::time::Instant;

fn shot(u: &Window, name: &str) {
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
fn later(u: &Window, ms: u64, f: impl FnOnce(&Window) + 'static) {
    let weak = u.as_weak();
    Timer::single_shot(Duration::from_millis(ms), move || {
        if let Some(u) = weak.upgrade() {
            f(&u)
        }
    });
}
fn finish() {
    fs::write(home().join("success"), "ok").unwrap();
    slint::quit_event_loop().unwrap();
}
fn ready(u: &Window, f: impl FnOnce(&Window) + 'static) {
    fn wait(u: &Window, start: Instant, f: Box<dyn FnOnce(&Window)>) {
        assert!(start.elapsed().as_secs() < 45, "scan/install timed out");
        if u.get_scanning() || u.get_installing() || APP.with_borrow(|a| a.child.is_some()) {
            later(u, 120, move |u| wait(u, start, f));
        } else {
            later(u, 220, move |u| f(u));
        }
    }
    wait(u, Instant::now(), Box::new(f));
}
fn cycle(u: &Window, mut ids: Vec<String>) {
    if let Some(id) = ids.pop() {
        u.invoke_manage("on".into(), id.into());
        ready(u, move |u| cycle(u, ids));
    } else {
        let active = plugins::current();
        for addon in active.iter() {
            assert!(addon.active(), "{}: {}", addon.info.id, addon.problem);
        }
        assert!(active.len() >= 6);
        shot(u, "plugins");
        if active.iter().any(|p| p.info.id == "domain-example") {
            u.invoke_manage("domains".into(), "domain-example".into());
            assert_eq!(u.get_domains().row_count(), 1);
            assert!(!u.get_domains().row_data(0).unwrap().granted);
            later(u, 200, |u| {
                shot(u, "access");
                u.invoke_manage("grant".into(), "example.org".into());
                ready(u, |u| {
                    assert!(u.get_domains().row_data(0).unwrap().granted);
                    u.invoke_manage("revoke".into(), "example.org".into());
                    ready(u, |u| {
                        assert!(!u.get_domains().row_data(0).unwrap().granted);
                        u.set_inspector("".into());
                        exercise_playback(u);
                    });
                });
            });
        } else {
            exercise_playback(u);
        }
    }
}

fn exercise_playback(u: &Window) {
    u.set_manager(false);
    assert!(u.get_count() > 0);
    assert!(!u.get_alternative().is_empty());
    later(u, 720, |u| {
        shot(u, "library");
        let start = Instant::now();
        u.invoke_adjust("volume".into(), 0.);
        u.invoke_act("select".into(), 0);
        assert!(u.get_playing(), "{}", u.get_status());
        fs::write(
            home().join("start-ms"),
            start.elapsed().as_millis().to_string(),
        )
        .unwrap();
        later(u, 750, |u| {
            let before = u.get_current();
            assert!(u.get_pos() > 0.);
            u.set_query("xxxx-no-results".into());
            u.invoke_find(u.get_query());
            assert_eq!(u.get_songs().row_count(), 0);
            assert_eq!(u.get_current(), before);
            u.set_query("".into());
            u.invoke_find("".into());
            u.invoke_adjust("seek".into(), 0.4);
            u.invoke_manage("off".into(), "translation".into());
            ready(u, |u| {
                assert_eq!(u.get_current(), 0);
                assert!(u.get_playing());
                assert!(u.get_pos() >= 0.38, "seek {}", u.get_pos());
                u.invoke_act("play".into(), 0);
                assert!(!u.get_playing());
                u.invoke_act("step".into(), 1);
                assert!(u.get_playing());
                u.invoke_act("play".into(), 0);
                let ncm = APP.with_borrow(|a| {
                    a.player
                        .tracks
                        .iter()
                        .filter(|t| media::extension(t.path.as_ref()) == "ncm")
                        .count()
                });
                fs::write(home().join("extended-count"), u.get_count().to_string()).unwrap();
                u.invoke_manage("off".into(), "ncm".into());
                ready(u, move |u| {
                    assert!(!APP.with_borrow(|a| {
                        a.player
                            .tracks
                            .iter()
                            .any(|t| media::extension(t.path.as_ref()) == "ncm")
                    }));
                    let difference = ncm as i32;
                    fs::write(home().join("ncm-count"), difference.to_string()).unwrap();
                    if let Ok(n) = std::env::var("SIDEB_NCM_COUNT") {
                        assert_eq!(difference, n.parse::<i32>().unwrap());
                    }
                    u.invoke_manage("remove".into(), "ncm".into());
                    ready(u, move |_u| {
                        assert!(plugins::current().iter().all(|p| p.info.id != "ncm"));
                        finish();
                    });
                });
            });
        });
    });
}

pub fn start(u: &Window) {
    if std::env::var_os("SIDEB_HOME").is_none() || !std::env::args().any(|x| x == "--view-test") {
        return;
    }
    let log = home().join("view-error.txt");
    std::panic::set_hook(Box::new(move |info| {
        let _ = fs::write(&log, info.to_string());
        std::process::exit(101);
    }));
    let mode = std::env::var("SIDEB_PROBE").unwrap_or_default();
    let param = |name: &str, default| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    u.window().set_size(slint::PhysicalSize::new(
        param("SIDEB_W", 1000),
        param("SIDEB_H", 656),
    ));
    if mode == "startup" {
        later(u, 1, |u| {
            // Wait for a complete snapshot, not merely a constructed window.
            let _ = u.window().take_snapshot().unwrap();
            fs::write(home().join("first"), "ok").unwrap();
            fn wait_for_index(u: &Window) {
                if u.get_scanning() {
                    later(u, 10, wait_for_index);
                    return;
                }
                let _ = u.window().take_snapshot().unwrap();
                fs::write(home().join("loaded"), u.get_count().to_string()).unwrap();
                later(u, 3700, |_| finish());
            }
            wait_for_index(u);
        });
        return;
    }
    if let Ok(path) = std::env::var("SIDEB_TEST_LIBRARY") {
        APP.with_borrow_mut(|a| a.player.volume(0.));
        u.invoke_prompt_path();
        assert!(u.get_entering());
        u.invoke_submit_path("not-an-absolute-path".into());
        assert!(u.get_entering());
        u.invoke_act("dismiss".into(), 0);
        u.invoke_submit_path(path.into());
        assert!(!u.get_entering());
    }
    ready(u, move |u| match mode.as_str() {
        "empty" => {
            assert_eq!(u.get_count(), 0);
            assert!(plugins::current().is_empty());
            shot(u, "empty");
            u.invoke_prompt_path();
            later(u, 100, |u| {
                shot(u, "path");
                finish();
            });
        }
        "install" => {
            assert!(plugins::current().is_empty());
            let count = u.get_count();
            fs::write(home().join("basic-count"), count.to_string()).unwrap();
            shot(u, "basic");
            let packages = fs::read_dir(platform::app_dir().join("Plugins"))
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "sbp"))
                .collect();
            u.set_manager(true);
            manage(u, "install".into(), "".into(), Some(packages));
            ready(u, move |u| {
                assert_eq!(count, u.get_count());
                assert!(plugins::current().iter().all(|p| !p.enabled));
                assert!(!plugins::current().is_empty(), "{}", u.get_status());
                shot(u, "installed");
                let mut list = plugins::current()
                    .iter()
                    .map(|p| p.info.id.clone())
                    .collect::<Vec<_>>();
                list.sort_by_key(|id| match id.as_str() {
                    "studio" => 3,
                    "lyrics" => 2,
                    "ncm" => 0,
                    _ => 1,
                });
                cycle(u, list);
            });
        }
        "large" => {
            let start = Instant::now();
            let tracks = (0..100000)
                .map(|i| media::Track {
                    path: format!("/tmp/{i}"),
                    title: format!("Track {i:05}"),
                    artist: "夜間ラジオ".into(),
                    seconds: 200.,
                    ..Default::default()
                })
                .collect();
            APP.with_borrow_mut(|a| {
                a.player.change_root("Station".into());
                a.player.install(tracks);
                a.rows(u);
                a.display(u);
            });
            let install = start.elapsed().as_millis();
            assert_eq!(u.get_songs().row_count(), 100000);
            later(u, 620, move |u| {
                shot(u, "large");
                let start = Instant::now();
                u.set_query("99999".into());
                u.invoke_find(u.get_query());
                assert_eq!(u.get_songs().row_count(), 1);
                fs::write(
                    home().join("large-ms"),
                    format!("{install},{}", start.elapsed().as_millis()),
                )
                .unwrap();
                later(u, 380, |u| {
                    shot(u, "filter");
                    finish();
                })
            })
        }
        "handoff" => {
            assert!(u.get_count() > 0 && !u.get_alternative().is_empty());
            u.invoke_adjust("volume".into(), 0.);
            u.invoke_act("select".into(), 0);
            assert!(u.get_playing());
            u.invoke_adjust("seek".into(), 0.25);
            later(u, 400, |u| {
                u.invoke_act("open".into(), 0);
                assert!(APP.with_borrow(|a| a.child.is_some()));
                ready(u, |u| {
                    assert!(u.get_playing(), "{}", u.get_status());
                    assert!(u.get_pos() >= 0.25);
                    assert!(home().join("frontend-result").exists());
                    shot(u, "returned");
                    finish();
                });
            });
        }
        "watch" => {
            fs::write(home().join("ready"), u.get_count().to_string()).unwrap();
            let start = u.get_count();
            later(u, 3000, move |u| {
                assert_eq!(u.get_count(), start + 1);
                fs::write(home().join("added"), b"ok").unwrap();
                later(u, 3000, move |u| {
                    assert_eq!(u.get_count(), start);
                    finish();
                })
            });
        }
        "live" => {
            fs::write(home().join("ready"), "ok").unwrap();
        }
        _ => {
            later(u, 730, |u| {
                shot(u, "library");
                u.set_manager(true);
                later(u, 330, |u| {
                    shot(u, "plugins");
                    finish();
                })
            });
        }
    })
}
