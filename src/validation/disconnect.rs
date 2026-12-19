//! Exercise the real loader and view clock without unplugging a system device.
use super::*;

pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    load_root(u, false);
    until(u, 200, indexed, |u| {
        APP.with_borrow_mut(|a| a.d.volume(0.));
        dispatch(u, "play", 0);
        dispatch(u, "listen", 0);
        until(
            u,
            100,
            |u| u.get_playing() && APP.with_borrow(|a| a.d.s.pos > 0.3),
            unplug,
        );
    });
}

fn unplug(u: &Studio) {
    let (id, before) = APP.with_borrow(|a| {
        let audio = a.d.audio.as_ref().unwrap();
        audio.simulate_disconnect();
        (a.d.current().unwrap(), a.d.s.pos)
    });
    until(
        u,
        30,
        |u| !u.get_playing(),
        move |u| {
            let paused = APP.with_borrow(|a| {
                assert_eq!(a.d.current(), Some(id));
                assert!(a.d.audio.is_none() && !a.d.playing());
                assert!(a.d.s.pos >= before);
                a.d.s.pos
            });
            after(u, 500, move |u| {
                assert_eq!(APP.with_borrow(|a| a.d.s.pos), paused);
                dispatch(u, "seek", 300);
                let target = APP.with_borrow(|a| a.d.s.pos);
                assert!(!u.get_playing() && target > paused);
                dispatch(u, "toggle", 0);
                until(
                    u,
                    120,
                    move |u| u.get_playing() && APP.with_borrow(|a| a.d.s.pos > target + 0.1),
                    move |u| {
                        assert_eq!(APP.with_borrow(|a| a.d.current()), Some(id));
                        dispatch(u, "toggle", 0);
                        assert!(!u.get_playing());
                        complete();
                    },
                );
            })
        },
    );
}
