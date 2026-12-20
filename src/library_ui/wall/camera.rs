//! Camera coordinates are in grid units. Input, hit testing, and rendering
//! share the same projection. Motion runs on the existing display pacer.
use super::layout::{Bounds, Square};
use std::time::Instant;

pub type Point = [f64; 2];

/// Stable over the entire animation, even as tiles enter or leave the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Zoom {
    pub focus: [i64; 2],
    pub viewport: Bounds,
}

impl Zoom {
    pub fn center(self) -> Point {
        self.focus.map(|x| x as f64 + 0.5)
    }
}

#[derive(Debug)]
struct Press {
    start: Point,
    last: Point,
    time: Instant,
    dragging: bool,
}

#[derive(Default)]
pub struct Camera {
    pub center: Point,
    pub unit: f64,
    pub size: Point,
    target: f64,
    pivot: Point,
    pub(super) zoom: Option<Zoom>,
    velocity: Point,
    down: Option<Press>,
    last_frame: Option<Instant>,
}

const THRESHOLD: f64 = 6.;
const MIN_STEP: f64 = 0.04;
const FRICTION: f64 = 0.19;

fn length([x, y]: Point) -> f64 {
    x.hypot(y)
}

impl Camera {
    pub fn resize(&mut self, size: Point, songs: usize) {
        if self.size == size || size[0] < 1. || size[1] < 1. {
            return;
        }
        self.size = size;
        if self.unit == 0. {
            self.center = [8., 5.5];
            let [w, h] = size;
            self.unit = if songs <= 12 {
                (w / 15.3).max(h / 10.45)
            } else {
                (w / 21.7).max(h / 14.5)
            }
            .round();
        }
        self.unit = self.limit(self.unit);
        self.stop();
    }

    fn limit(&self, unit: f64) -> f64 {
        // Bound the number of live squares independently of monitor size.
        let [w, h] = self.size;
        // At the widest view a small sleeve is still a 35 px click target.
        let min = (w / 62.).max(h / 45.).max(18.);
        unit.clamp(min, (w / 8.).max(h / 5.).max(110.).max(min))
    }

    pub fn bounds(&self) -> Bounds {
        let [x, y] = self.center;
        let [w, h] = self.size.map(|s| s / (2. * self.unit));
        Bounds {
            left: (x - w).floor() as i64,
            top: (y - h).floor() as i64,
            right: (x + w).ceil() as i64,
            bottom: (y + h).ceil() as i64,
        }
    }

    pub(super) fn marker(
        &self,
        squares: &[Square],
        pinned: Option<Square>,
        is_current: impl Fn(usize) -> bool,
    ) -> Option<usize> {
        let mut nearest = None;
        let mut best = f64::INFINITY;
        for (i, &s) in squares.iter().enumerate() {
            if !is_current(s.index) {
                continue;
            }
            let half = s.span as f64 * self.unit / 2.;
            let dx = (s.x as f64 - self.center[0]) * self.unit + half;
            let dy = (s.y as f64 - self.center[1]) * self.unit + half;
            if dx.abs() > self.size[0] * 0.5 + half - 32.
                || dy.abs() > self.size[1] * 0.5 + half - 32.
            {
                continue;
            }
            if Some(s) == pinned {
                return Some(i);
            }
            let distance = dx * dx + dy * dy;
            if distance < best {
                nearest = Some(i);
                best = distance;
            }
        }
        nearest
    }

    pub fn world(&self, screen: Point) -> Point {
        std::array::from_fn(|i| self.center[i] + (screen[i] - self.size[i] * 0.5) / self.unit)
    }

    /// Compare two world positions in logical pixels. Allow hand jitter
    /// without treating a sweep across a large sleeve as a resting pointer.
    pub fn near(&self, a: Point, b: Point) -> bool {
        let radius = (self.unit * 0.085).clamp(6., 16.);
        length([b[0] - a[0], b[1] - a[1]]) * self.unit < radius
    }

    pub fn stop(&mut self) {
        self.down = None;
        self.target = self.unit;
        self.zoom = None;
        self.velocity = [0.; 2];
        self.last_frame = None;
    }

    pub fn press(&mut self, point: Point, time: Instant) {
        self.stop();
        self.down = Some(Press {
            start: point,
            last: point,
            time,
            dragging: false,
        });
    }

    pub fn drag(&mut self, point: Point, now: Instant) {
        let Some(p) = self.down.as_mut() else { return };
        if !p.dragging {
            let offset = [point[0] - p.start[0], point[1] - p.start[1]];
            let distance = length(offset);
            if distance < THRESHOLD {
                return;
            }
            // Only the distance beyond the click tolerance belongs to
            // the pan. Crossing the threshold must not jump by six pixels.
            for (x, delta) in p.last.iter_mut().zip(offset) {
                *x += delta * THRESHOLD / distance;
            }
            p.dragging = true;
        }
        let dt = now
            .saturating_duration_since(p.time)
            .as_secs_f64()
            .clamp(0.0001, 0.1);
        let blend = 1. - (-dt / 0.024).exp();
        for (i, &coord) in point.iter().enumerate() {
            let delta = coord - p.last[i];
            self.center[i] -= delta / self.unit;
            self.velocity[i] += (delta / dt - self.velocity[i]) * blend;
        }
        p.last = point;
        p.time = now;
    }

    /// Secondary clicks stop the wall but never impart a fling, even
    /// when the mouse was moved before the button came up.
    pub fn menu_origin(&mut self, point: Point) -> Option<Point> {
        let p = self.down.take()?;
        let offset = [point[0] - p.start[0], point[1] - p.start[1]];
        (!p.dragging && length(offset) < THRESHOLD).then_some(p.start)
    }

    /// A release only counts as a click when the whole gesture stayed put.
    pub fn release(&mut self, point: Point, now: Instant, still: bool) -> Option<Point> {
        let last = self.down.as_ref()?.last;
        if point != last {
            self.drag(point, now);
        }
        let p = self.down.take()?;
        if !p.dragging {
            return Some(p.start);
        }
        let speed = length(self.velocity);
        if still || now.saturating_duration_since(p.time).as_millis() > 80 || speed < 35. {
            self.stop();
        } else {
            let cap = self.size[0].min(self.size[1]) * 2.6;
            self.velocity = self.velocity.map(|v| v * (cap / speed).min(1.));
            self.last_frame = Some(now);
        }
        None
    }

    pub fn wheel(&mut self, point: Point, dy: f64, now: Instant, still: bool) {
        if self.down.is_some() || dy == 0. || !dy.is_finite() {
            return;
        }
        self.pivot = point;
        self.velocity = [0.; 2];
        self.target = self.limit(self.target * (dy * 0.002).clamp(-1., 1.).exp());
        // The pivot stays fixed in world space. Predict the final viewport
        // once per wheel event rather than requesting every intermediate size.
        self.zoom = (dy > 0. && self.target >= self.unit).then(|| {
            let focus = self.world(point);
            let [x, y] = point;
            let [w, h] = self.size;
            Zoom {
                focus: focus.map(|v| v.floor() as i64),
                viewport: Bounds {
                    left: (focus[0] - x / self.target).floor() as i64,
                    top: (focus[1] - y / self.target).floor() as i64,
                    right: (focus[0] + (w - x) / self.target).ceil() as i64,
                    bottom: (focus[1] + (h - y) / self.target).ceil() as i64,
                },
            }
        });
        if still {
            self.scale(self.target);
            self.last_frame = None;
        } else {
            self.last_frame.get_or_insert(now);
        }
    }

    fn scale(&mut self, unit: f64) {
        let before = self.world(self.pivot);
        self.unit = unit;
        let after = self.world(self.pivot);
        for i in 0..2 {
            self.center[i] += before[i] - after[i];
        }
    }

    pub fn dragging(&self) -> bool {
        self.down.as_ref().is_some_and(|p| p.dragging)
    }

    /// A label has a different placement at the smallest zoom. Don't
    /// unfold it mid-gesture while its anchor is still changing rapidly.
    pub fn zooming(&self) -> bool {
        (self.target - self.unit).abs() > self.unit * 0.018
    }

    pub fn requested_unit(&self) -> f64 {
        self.target
    }

    pub fn moving(&self) -> bool {
        self.last_frame.is_some() || self.dragging()
    }

    /// Integrate drag decay in seconds so travel is independent of refresh rate.
    pub fn advance(&mut self, now: Instant) -> bool {
        let Some(last) = self.last_frame else {
            return false;
        };
        let dt = now.saturating_duration_since(last).as_secs_f64().min(0.05);
        if self.target != self.unit {
            let delta = (self.unit - self.target) * (-dt / 0.062).exp();
            self.scale(if delta.abs() < 0.005 {
                self.target
            } else {
                self.target + delta
            });
        }
        let decay = (-dt / FRICTION).exp();
        for i in 0..2 {
            self.center[i] -= self.velocity[i] * FRICTION * (1. - decay) / self.unit;
            self.velocity[i] *= decay;
        }
        let active = self.unit != self.target || length(self.velocity) * FRICTION > MIN_STEP;
        self.last_frame = active.then_some(now);
        active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn wheel_locks_the_song_to_the_pointer_at_every_frame() {
        let mut c = Camera::default();
        c.resize([2300., 1440.], 120);
        let mut now = Instant::now();
        for (i, delta) in [120., -240., 6000., -6000., 60.].into_iter().enumerate() {
            let p = [27. + i as f64 * 413., 1020.];
            let expected = c.world(p);
            let old = c.unit;
            c.wheel(p, delta, now, false);
            let requested = c.requested_unit();
            let zoom = c.zoom;
            if delta > 0. {
                let predicted = zoom.unwrap();
                assert_eq!(predicted.focus, expected.map(|x| x.floor() as i64));
            } else {
                assert_eq!(zoom, None);
            }
            for _ in 0..160 {
                now += Duration::from_millis(8);
                c.advance(now);
                let got = c.world(p);
                for k in 0..2 {
                    assert!((expected[k] - got[k]).abs() < 1e-9);
                }
            }
            assert!(!c.moving());
            assert_eq!(requested, c.unit);
            if let Some(zoom) = zoom {
                assert_eq!(zoom.viewport, c.bounds());
            }
            assert!((c.unit - old) * delta > 0.);
            assert!(c.bounds().squares(999_999).len() < 300);
        }
    }
    #[test]
    fn zoom_out_expands_the_view_and_bounds_the_live_set() {
        for size in [
            [930., 610.],
            [1180., 758.],
            [2560., 1440.],
            [3840., 2160.],
            [5120., 1440.],
        ] {
            let mut c = Camera::default();
            c.resize(size, 1_000_000);
            for _ in 0..10 {
                c.wheel([100., 120.], -1000., Instant::now(), true);
            }
            let b = c.bounds();
            assert!(b.right - b.left >= 51);
            assert!(c.unit * 2. >= 36.);
            assert!(b.window(None).squares(1_000_000).len() < 310);
        }
    }

    #[test]
    fn playing_badge_prefers_clicked_copy_even_when_another_is_closer() {
        let mut c = Camera::default();
        c.resize([1000., 800.], 36);
        c.center = [0., 0.];
        c.unit = 100.;
        let tile = |x| Square {
            x,
            y: -1,
            span: 2,
            index: 4,
        };
        let cells = [tile(-1), tile(2), tile(6)];
        assert_eq!(c.marker(&cells, None, |_| true), Some(0));
        assert_eq!(c.marker(&cells, Some(cells[1]), |_| true), Some(1));
        assert_eq!(c.marker(&cells, Some(cells[2]), |_| true), Some(0));
        assert_eq!(c.marker(&cells, Some(cells[1]), |_| false), None);
        c.center[0] = 8.;
        assert_eq!(c.marker(&cells, Some(cells[0]), |_| true), Some(2));
    }

    #[test]
    fn crossing_click_tolerance_cannot_jump_the_wall() {
        let mut c = Camera::default();
        c.resize([1180., 758.], 42);
        let start = Instant::now();
        let center = c.center;
        c.press([100., 200.], start);
        for i in 1..20 {
            c.drag([100. + i as f64, 200.], start + Duration::from_millis(i));
            let travel = (center[0] - c.center[0]) * c.unit;
            assert!((travel - (i as f64 - THRESHOLD).max(0.)).abs() < 1e-8);
        }
    }

    #[test]
    fn hover_intent_measures_relative_travel_at_any_scale() {
        let mut c = Camera::default();
        c.resize([2560., 1440.], 71);
        let p = [540., 360.];
        for unit in [18., 42., 167., 320.] {
            c.unit = unit;
            let anchor = c.world(p);
            assert!(c.near(anchor, c.world([543., 362.])));
            assert!(!c.near(anchor, c.world([565., 360.])));
            c.center[0] += 24. / c.unit;
            assert!(!c.near(anchor, c.world(p)));
            assert!(c.near(anchor, c.world([516., 360.])));
        }
    }

    #[test]
    fn context_press_freezes_inertia_and_cannot_fling_or_retarget() {
        let mut c = Camera::default();
        c.resize([1180., 758.], 42);
        let t = Instant::now();
        let p = [100., 140.];
        c.press([40., 140.], t);
        c.release(p, t + Duration::from_millis(25), false);
        assert!(c.moving());
        let center = c.center;
        c.press(p, t + Duration::from_millis(32));
        assert!(!c.advance(t + Duration::from_millis(200)));
        assert_eq!(c.menu_origin([240., 140.]), None);
        assert!(!c.moving());
        assert_eq!(c.center, center);
        c.press(p, t + Duration::from_millis(300));
        assert_eq!(c.menu_origin([103., 141.]), Some(p));
        assert_eq!(c.menu_origin(p), None);
    }

    #[test]
    fn drag_and_click_are_mutually_exclusive() {
        let mut c = Camera::default();
        c.resize([900., 600.], 12);
        let start = Instant::now();
        c.press([100., 80.], start);
        assert_eq!(c.release([103., 80.], start, false), Some([100., 80.]));
        c.press([100., 80.], start);
        assert!(!c.dragging());
        c.drag([230., 40.], start + Duration::from_millis(10));
        assert!(c.dragging());
        assert!(
            c.release([100., 80.], start + Duration::from_millis(16), false)
                .is_none()
        );
        assert!(c.moving());
        assert!(!c.dragging());
        c.press([100., 80.], start);
        assert!(!c.moving());
        assert!(c.release([200., 80.], start, true).is_none());
        assert!(!c.moving());
        c.wheel([350., 260.], 120., start, true);
        assert!(!c.moving());
    }
}
