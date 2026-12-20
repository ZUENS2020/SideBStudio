//! Exercise all artwork consumers in the same process. Do not include a
//! framebuffer readback in these timings or rely on a fixed loading delay.
use super::*;

pub(super) fn start(u: &Studio, drag: bool) {
    assert!(home().join("test-ui.flag").is_file());
    until(
        u,
        400,
        |u| indexed(u) && u.get_albums().row_count() > 0,
        move |u| {
            if drag {
                mark("load-drag", Duration::ZERO);
                dispatch(u, "home-view", 0);
                until(u, 60, |u| u.get_wall_cells().row_count() > 0, wall::pan);
            } else {
                // Give Slint the resize event before checking the shelf.
                // The timer still starts before set_size, including reflow.
                after(u, 8, |u| visit(u, 0));
            }
        },
    );
}

fn visit(u: &Studio, step: usize) {
    let ready = match step {
        0 => "home-settled",
        1 => {
            mark("songs", Duration::ZERO);
            dispatch(u, "nav", 3);
            "songs-settled"
        }
        2 => {
            mark("albums", Duration::ZERO);
            dispatch(u, "nav", 2);
            "albums-settled"
        }
        3 => {
            mark("return", Duration::ZERO);
            dispatch(u, "nav", 7);
            "return-settled"
        }
        4 | 6 => {
            mark("wall-enter", Duration::ZERO);
            dispatch(u, "home-view", 0);
            "wall-settled"
        }
        5 => {
            mark("wall-leave", Duration::ZERO);
            dispatch(u, "home-view", 0);
            "home-again"
        }
        7 => {
            mark("queue-open", Duration::ZERO);
            // Leave while the wall has artwork and use the real queue window.
            dispatch(u, "home-view", 0);
            dispatch(u, "panel", 0);
            "queue-settled"
        }
        8 => {
            assert!(u.get_panel());
            mark("queue-scroll", Duration::ZERO);
            let y = (u.get_queue_count() as f32 * 58. - (u.get_queue_height() - 104.)).max(0.);
            u.set_queue_y(-y);
            u.invoke_queue_window();
            "scroll-settled"
        }
        9 => {
            assert!(u.get_panel());
            dispatch(u, "panel", 0);
            mark("rapid-navigation", Duration::ZERO);
            // Later callbacks may arrive after the album ordering has changed.
            for dest in [1, 0, 2, 3] {
                dispatch(u, "nav", dest);
            }
            "rapid-settled"
        }
        _ => {
            assert!(!u.get_wall_active());
            APP.with_borrow(|a| a.shelf.check_artwork(u));
            report();
            complete();
            return;
        }
    };
    sample(u, step, ready, 0, None);
}

fn sample(u: &Studio, step: usize, ready: &'static str, attempt: u32, previous: Option<usize>) {
    assert!(attempt < 4000, "artwork never settled at {step}");
    let wall = matches!(step, 4 | 6);
    let (label, count) = if wall {
        (
            "wall-art",
            u.get_wall_cells()
                .iter()
                .filter(|c| c.art.size().width > 0)
                .count(),
        )
    } else if matches!(step, 7 | 8) {
        (
            "queue-art",
            u.get_upcoming()
                .iter()
                .filter(|c| c.art.size().width > 0)
                .count(),
        )
    } else if matches!(step, 1 | 9) {
        (
            "list-art",
            u.get_songs()
                .iter()
                .filter(|c| c.art.size().width > 0)
                .count(),
        )
    } else {
        (
            "grid-art",
            u.get_albums()
                .iter()
                .filter(|c| c.art.size().width > 0)
                .count(),
        )
    };
    if previous != Some(count) {
        mark(label, Duration::from_micros(count as u64));
    }
    if (!wall || u.get_wall_cells().row_count() > 0)
        && APP.with_borrow(|a| a.shelf.art_ready() && (step != 0 || a.shelf.home_ready(u)))
    {
        if matches!(step, 1 | 7..=9) {
            APP.with_borrow(|a| a.shelf.check_artwork(u));
        }
        mark(ready, Duration::from_micros(count as u64));
        after(u, 250, move |u| visit(u, step + 1));
    } else {
        after(u, 8, move |u| {
            sample(u, step, ready, attempt + 1, Some(count))
        });
    }
}
