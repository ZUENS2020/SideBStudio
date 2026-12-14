//! On Windows wait for the containing monitor's vblank off the UI thread.
//! If a monitor is unavailable (e.g. remote desktop), use absolute frame
//! deadlines. Static scenes, hidden and minimized windows never poll.
use std::time::{Duration, Instant};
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
        let next = if candidate <= now || candidate > now + period * 2 {
            now + period
        } else {
            candidate
        };
        self.next = Some(next);
        next
    }
}
#[cfg(windows)]
#[derive(Clone, Copy)]
struct Pulse {
    id: u64,
    target: usize,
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
#[cfg(windows)]
pub struct Pacer {
    timeline: Timeline,
    period: Duration,
    target: usize,
    sequence: u64,
    posted: std::sync::Arc<std::sync::atomic::AtomicU64>,
    wake: std::sync::mpsc::SyncSender<Pulse>,
}
#[cfg(windows)]
impl Pacer {
    pub fn new(weak: slint::Weak<crate::Studio>) -> Self {
        use slint::{ComponentHandle, winit_030::WinitWindowAccessor};
        let (wake, rx) = std::sync::mpsc::sync_channel::<Pulse>(1);
        let posted = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let signal = posted.clone();
        std::thread::spawn(move || {
            let mut clock = output::Clock::default();
            #[cfg(feature = "view-tests")]
            let delay = std::env::var("SIDEB_QA_PHASE_US")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
                .min(4000);
            while let Ok(p) = rx.recv() {
                clock.wait(p);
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
            posted,
            wake,
        }
    }
    pub fn update(&mut self, millihertz: u32, target: usize) {
        if !(24000..=1000000).contains(&millihertz) {
            return;
        }
        let period = Duration::from_secs_f64(1000. / millihertz as f64);
        if self.period != period || self.target != target {
            self.period = period;
            self.target = target;
            self.timeline.next = None;
        }
    }
    pub fn too_early(&self, now: Instant) -> bool {
        self.timeline.next.is_some_and(|due| {
            if self.target == 0 {
                return now + self.period / 5 < due;
            }
            self.posted.load(std::sync::atomic::Ordering::Acquire) != self.sequence
                && now < due + self.period
        })
    }
    pub fn arm(&mut self, now: Instant, active: bool) -> bool {
        if !active {
            self.timeline.next = None;
            return false;
        }
        let deadline = self.timeline.schedule(now, self.period);
        self.sequence = self.sequence.wrapping_add(1);
        let p = Pulse {
            id: self.sequence,
            target: self.target,
            period: self.period,
            deadline,
        };
        if self.wake.try_send(p).is_err() {
            self.timeline.next = None;
            return false;
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
