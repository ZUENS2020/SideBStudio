//! One control block per output stream. No UI operation waits for an audio callback.
use rodio::cpal::StreamError;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

const NO_SEEK: u32 = u32::MAX;

pub(super) struct Transport {
    pub volume: AtomicU32,
    lost: AtomicBool,
    // Latest seek wins. Until it is consumed, also display its target while paused.
    target: AtomicU32,
    pub position: AtomicU32,
    pub seek_failed: AtomicBool,
}

impl Transport {
    pub fn new(volume: f32, position: f32) -> Self {
        Self {
            volume: AtomicU32::new(volume.to_bits()),
            lost: AtomicBool::new(false),
            target: AtomicU32::new(NO_SEEK),
            position: AtomicU32::new(position.to_bits()),
            seek_failed: AtomicBool::new(false),
        }
    }

    pub fn stream_error(&self, error: StreamError) {
        // A short underrun alone does not mean the endpoint disappeared.
        if !matches!(error, StreamError::BufferUnderrun) {
            self.disconnect();
        }
    }

    pub fn disconnect(&self) {
        self.lost.store(true, Ordering::Release);
    }

    pub fn disconnected(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }

    pub fn seek(&self, seconds: f32) {
        self.target.store(seconds.to_bits(), Ordering::Release);
    }

    pub fn pending(&self) -> Option<f32> {
        let bits = self.target.load(Ordering::Acquire);
        (bits != NO_SEEK).then(|| f32::from_bits(bits))
    }

    pub fn finish_seek(&self, target: f32, success: bool) {
        if success {
            self.position.store(target.to_bits(), Ordering::Relaxed);
        }
        // A second drag may have been posted during the decoder seek.
        if self
            .target
            .compare_exchange(
                target.to_bits(),
                NO_SEEK,
                Ordering::Release,
                Ordering::Relaxed,
            )
            .is_ok()
            && !success
        {
            self.seek_failed.store(true, Ordering::Release);
        }
    }
}

// Some drivers stop calling us without reporting an error. Monitor the raw
// output clock (including buffered silence), only on the deck's existing tick.
#[derive(Default)]
pub(super) struct Watchdog(Option<(u32, Instant)>);

impl Watchdog {
    pub fn stalled(&mut self, position: u32, now: Instant) -> bool {
        if let Some((last, since)) = self.0
            && last == position
        {
            return now.duration_since(since) >= Duration::from_secs(2);
        }
        self.0 = Some((position, now));
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_errors_are_latched_per_stream() {
        for error in [
            StreamError::DeviceNotAvailable,
            StreamError::StreamInvalidated,
        ] {
            let old = Transport::new(0., 0.);
            let new = Transport::new(0., 0.);
            old.stream_error(StreamError::BufferUnderrun);
            assert!(!old.disconnected());
            old.stream_error(error);
            assert!(old.disconnected());
            assert!(!new.disconnected());
        }
    }

    #[test]
    fn a_late_seek_cannot_erase_new_input() {
        let t = Transport::new(0., 0.);
        t.seek(0.);
        t.seek(15.);
        t.finish_seek(0., true);
        assert_eq!(t.pending(), Some(15.));
        t.finish_seek(15., false);
        assert_eq!(t.pending(), None);
        assert!(t.seek_failed.load(Ordering::Acquire));
    }

    #[test]
    fn detect_stopped_callbacks_but_allow_brief_stalls() {
        let start = Instant::now();
        let mut watch = Watchdog::default();
        assert!(!watch.stalled(0, start));
        assert!(!watch.stalled(0, start + Duration::from_secs(1)));
        assert!(!watch.stalled(1, start + Duration::from_secs(2)));
        assert!(watch.stalled(1, start + Duration::from_secs(4)));
    }
}
