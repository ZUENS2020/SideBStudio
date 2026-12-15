//! Drive animations at up to 120 fps without changing the display mode.
//! Above the cap use absolute deadlines: rounding to a whole number of
//! vblanks would reduce a 144 Hz display to 72 fps and 200 Hz to 100 fps.
//! Idle scenes don't wake the worker. Input and animation share one clock.
use std::time::{Duration, Instant};

pub const MAX_FPS: u32 = 120;

fn rate(millihertz: u32) -> u32 {
    if millihertz == 0 {
        60_000
    } else {
        millihertz.min(MAX_FPS * 1000)
    }
}

#[derive(Default)]
struct Timeline {
    next: Option<Instant>,
}
impl Timeline {
    fn schedule(&mut self, now: Instant, period: Duration) -> Instant {
        let candidate = self
            .next
            .map(|deadline| deadline + period)
            .unwrap_or(now + period);
        // A late wake must not be followed by a near-simultaneous catch-up.
        let next = if candidate <= now + period / 4 || candidate > now + period * 2 {
            now + period
        } else {
            candidate
        };
        self.next = Some(next);
        next
    }
}
#[derive(Clone, Copy)]
struct Pulse {
    id: u64,
    #[cfg(windows)]
    target: usize,
    #[cfg(windows)]
    period: Duration,
    deadline: Instant,
}
#[cfg(windows)]
mod output {
    use super::*;
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, IDXGIOutput};
    #[derive(Default)]
    pub(super) struct Clock {
        key: Option<(usize, Duration)>,
        output: Option<IDXGIOutput>,
        retry: Option<Instant>,
        last: Option<Instant>,
    }
    fn find(monitor: usize) -> Option<IDXGIOutput> {
        if monitor == 0 {
            return None;
        }
        // SAFETY: The COM wrappers own all interface references. The monitor
        // value is only compared, never dereferenced. No graphics device,
        // context or window handle escapes this thread.
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            for i in 0.. {
                let Ok(adapter) = factory.EnumAdapters1(i) else {
                    break;
                };
                for j in 0.. {
                    let Ok(surface) = adapter.EnumOutputs(j) else {
                        break;
                    };
                    if surface
                        .GetDesc()
                        .is_ok_and(|desc| desc.Monitor.0 as usize == monitor)
                    {
                        return Some(surface);
                    }
                }
            }
        }
        None
    }
    impl Clock {
        pub(super) fn wait(&mut self, p: Pulse) {
            if p.target == 0 {
                std::thread::sleep(p.deadline.saturating_duration_since(Instant::now()));
                return;
            }
            let key = (p.target, p.period);
            let start = Instant::now();
            if self.key != Some(key) || self.retry.is_some_and(|t| start >= t) {
                self.key = Some(key);
                self.output = find(p.target);
                self.retry = self
                    .output
                    .is_none()
                    .then_some(start + Duration::from_secs(15));
                self.last = None;
            }
            if let Some(out) = self.output.as_ref() {
                // SAFETY: this owned output is used only by the clock thread.
                let ok = unsafe { out.WaitForVBlank() }.is_ok();
                let now = Instant::now();
                let early = self
                    .last
                    .is_some_and(|prev| now.duration_since(prev) < p.period / 3);
                self.last = Some(now);
                if ok && !early {
                    return;
                }
                self.output = None;
                self.retry = Some(now + Duration::from_secs(15));
            }
            std::thread::sleep(p.deadline.saturating_duration_since(Instant::now()));
        }
    }
}
pub struct Pacer {
    timeline: Timeline,
    period: Duration,
    target: usize,
    sequence: u64,
    pending: Option<Instant>,
    posted: std::sync::Arc<std::sync::atomic::AtomicU64>,
    wake: std::sync::mpsc::SyncSender<Pulse>,
}
impl Pacer {
    pub fn new(weak: slint::Weak<crate::Studio>) -> Self {
        use slint::{ComponentHandle, winit_030::WinitWindowAccessor};
        let (wake, rx) = std::sync::mpsc::sync_channel::<Pulse>(1);
        let posted = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let signal = posted.clone();
        std::thread::spawn(move || {
            #[cfg(windows)]
            let mut clock = output::Clock::default();
            #[cfg(feature = "view-tests")]
            let delay = std::env::var("SIDEB_QA_PHASE_US")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
                .min(4000);
            while let Ok(p) = rx.recv() {
                #[cfg(windows)]
                clock.wait(p);
                #[cfg(not(windows))]
                std::thread::sleep(p.deadline.saturating_duration_since(Instant::now()));
                #[cfg(feature = "view-tests")]
                if delay > 0 {
                    std::thread::sleep(Duration::from_micros(delay));
                }
                let signal = signal.clone();
                if weak
                    .upgrade_in_event_loop(move |u| {
                        signal.store(p.id, std::sync::atomic::Ordering::Release);
                        let window = u.window();
                        if window.is_visible() && !window.is_minimized() {
                            window.with_winit_window(|w| w.request_redraw());
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            timeline: Timeline::default(),
            period: Duration::from_secs_f64(1. / 60.),
            target: 0,
            sequence: 0,
            pending: None,
            posted,
            wake,
        }
    }
    pub fn update(&mut self, millihertz: u32, target: usize) {
        let period = Duration::from_secs_f64(1000. / rate(millihertz) as f64);
        let target = if millihertz == 0 || millihertz > MAX_FPS * 1000 {
            0
        } else {
            target
        };
        if self.period != period || self.target != target {
            self.period = period;
            self.target = target;
            self.timeline.next = None;
            self.pending = None;
        }
    }
    pub fn too_early(&mut self, now: Instant) -> bool {
        let Some(due) = self.timeline.next else {
            return false;
        };
        if self.target == 0 {
            // A mouse event can arrive before the animation clock, even
            // when the last scene was static. Coalesce such draws but make
            // sure a native redraw is posted to present the final event.
            return now < due && self.enqueue(due);
        }
        self.posted.load(std::sync::atomic::Ordering::Acquire) != self.sequence
            && now < due + self.period
    }
    pub fn arm(&mut self, now: Instant, active: bool) -> bool {
        if !active && self.target != 0 {
            self.timeline.next = None;
            return false;
        }
        let deadline = self.timeline.schedule(now, self.period);
        active && self.enqueue(deadline)
    }
    fn enqueue(&mut self, deadline: Instant) -> bool {
        if self.pending == Some(deadline)
            && self.posted.load(std::sync::atomic::Ordering::Acquire) != self.sequence
        {
            return true;
        }
        let p = Pulse {
            id: self.sequence.wrapping_add(1),
            #[cfg(windows)]
            target: self.target,
            #[cfg(windows)]
            period: self.period,
            deadline,
        };
        if self.wake.try_send(p).is_err() {
            self.timeline.next = None;
            return false;
        }
        self.sequence = p.id;
        self.pending = Some(deadline);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cap_preserves_fractional_and_slow_displays() {
        assert_eq!(rate(0), 60_000);
        for mhz in [23_976, 59_940, 60_000, 90_000, 119_880, 120_000] {
            assert_eq!(rate(mhz), mhz);
        }
        for mhz in [120_001, 144_000, 165_000, 200_000, 240_000, 360_000] {
            assert_eq!(rate(mhz), 120_000);
        }
    }
    #[test]
    fn adjacent_input_draws_share_one_wake_and_idle_does_not_poll() {
        let (wake, rx) = std::sync::mpsc::sync_channel(1);
        let mut p = Pacer {
            timeline: Timeline::default(),
            period: Duration::ZERO,
            target: 0,
            sequence: 0,
            pending: None,
            posted: Default::default(),
            wake,
        };
        p.update(200_000, 1);
        let now = Instant::now();
        let dt = Duration::from_secs_f64(1. / 120.);
        assert_eq!(p.period, dt);
        assert_eq!(p.target, 0);
        assert!(!p.arm(now, false));
        assert!(rx.try_recv().is_err());
        for i in 1..=8 {
            assert!(p.too_early(now + Duration::from_millis(i)));
        }
        assert_eq!(rx.try_recv().unwrap().deadline, now + dt);
        assert!(rx.try_recv().is_err());
        assert!(!p.too_early(now + dt));
        assert!(!p.arm(now + dt, false));
        assert!(rx.try_recv().is_err());
        p.update(59_940, 0);
        assert!(p.timeline.next.is_none());
        assert_eq!(p.period, Duration::from_secs_f64(1000. / 59_940.));
    }
    #[test]
    fn monitor_deadlines_do_not_accumulate_timer_jitter() {
        for hz in [60., 90., 144., 165., 200., 240.] {
            let mut t = Timeline::default();
            let start = Instant::now();
            let dt = Duration::from_secs_f64(1. / hz);
            let mut next = t.schedule(start, dt);
            for _ in 1..1000 {
                next = t.schedule(next + Duration::from_micros(480), dt)
            }
            assert_eq!(next, start + dt * 1000);
            let stalled = next + dt * 23;
            assert_eq!(t.schedule(stalled, dt), stalled + dt);
        }
    }
}
