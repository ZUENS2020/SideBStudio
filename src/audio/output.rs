//! Last stage before Rodio's mixer. Keep floating-point headroom until after
//! volume and convert music to the device rate with a windowed-sinc filter.
use super::transport::Transport;
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

pub(super) struct OutputStage<S> {
    src: S,
    control: Arc<Transport>,
    origin: f64,
    frames: u64,
    rate: SampleRate,
    converter: Option<Converter>,
    gain: f32,
    channel: usize,
}

impl<S: Source> OutputStage<S> {
    pub(super) fn new(src: S, device: SampleRate, control: Arc<Transport>) -> Self {
        let rate = if src.channels().get() <= 2 {
            device
        } else {
            src.sample_rate()
        };
        let converter = (rate != src.sample_rate())
            .then(|| Converter::new(src.sample_rate().get(), rate.get()));
        Self {
            src,
            origin: f32::from_bits(control.position.load(Ordering::Relaxed)) as f64,
            frames: 0,
            control,
            rate,
            converter,
            gain: 0.,
            channel: 0,
        }
    }

    // Runs between complete frames. An absent device can never strand a
    // caller of Player::try_seek waiting for a reply from a stopped stream.
    fn service(&mut self) -> bool {
        if self.control.disconnected() {
            return false;
        }
        if let Some(pos) = self.control.pending() {
            let ok = self.try_seek(Duration::from_secs_f32(pos)).is_ok();
            self.control.finish_seek(pos, ok);
        } else {
            let seconds = self.origin + self.frames as f64 / f64::from(self.rate.get());
            self.control
                .position
                .store((seconds as f32).to_bits(), Ordering::Relaxed);
        }
        true
    }
}

impl<S: Source> Iterator for OutputStage<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let channels = self.src.channels().get() as usize;
        if self.channel == 0 {
            if self.frames.is_multiple_of(128) && !self.service() {
                return None;
            }
            self.frames += 1;
            self.gain = f32::from_bits(self.control.volume.load(Ordering::Relaxed));
            if let Some(c) = &mut self.converter {
                c.frame(&mut self.src, channels)?;
            }
        }
        let sample = match &self.converter {
            Some(c) => c.result[self.channel],
            None => self.src.next()?,
        };
        self.channel += 1;
        if self.channel == channels {
            self.channel = 0;
        }
        let y = sample * self.gain;
        Some(if y.is_finite() { y.clamp(-1., 1.) } else { 0. })
    }
}

impl<S: Source> Source for OutputStage<S> {
    fn current_span_len(&self) -> Option<usize> {
        if self.converter.is_none() {
            self.src.current_span_len()
        } else {
            None
        }
    }
    fn channels(&self) -> ChannelCount {
        self.src.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        self.src.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.src.try_seek(pos)?;
        self.origin = pos.as_secs_f64();
        self.frames = 0;
        self.channel = 0;
        if let Some(c) = &mut self.converter {
            c.reset();
        }
        Ok(())
    }
}

struct Converter {
    from: u64,
    to: u64,
    position: u64,
    read: u64,
    end: Option<u64>,
    taps: usize,
    phases: usize,
    kernels: Vec<f32>,
    // Mirrored ring for one contiguous dot product per channel.
    ring: [Vec<f32>; 2],
    head: usize,
    result: [f32; 2],
}
impl Converter {
    fn new(from: u32, to: u32) -> Self {
        let (mut a, mut b) = (from, to);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        // Common 44.1/48 kHz conversions need only 160 or 147 exact phases.
        let phases = (to / a).min(512) as usize;
        let ratio = (to as f64 / from as f64).min(1.);
        let taps = 2 * ((32. / ratio).ceil() as usize).min(128);
        let cutoff = 0.95 * ratio;
        let mut kernels = Vec::with_capacity(taps * (phases + 1));
        for p in 0..=phases {
            let start = kernels.len();
            for i in 0..taps {
                let x = i as f64 + 1. - taps as f64 / 2. - p as f64 / phases as f64;
                let t = std::f64::consts::PI * x;
                let w = t * 2. / taps as f64;
                let window = 0.42 + 0.5 * w.cos() + 0.08 * (2. * w).cos();
                let sinc = if t == 0. {
                    cutoff
                } else {
                    (t * cutoff).sin() / t
                };
                kernels.push((window * sinc) as f32);
            }
            let sum = kernels[start..].iter().sum::<f32>();
            for x in &mut kernels[start..] {
                *x /= sum
            }
        }
        Self {
            from: from.into(),
            to: to.into(),
            position: 0,
            read: 0,
            end: None,
            taps,
            phases,
            kernels,
            ring: std::array::from_fn(|_| vec![0.; 2 * taps]),
            head: 0,
            result: [0.; 2],
        }
    }
    fn reset(&mut self) {
        self.position = 0;
        self.read = 0;
        self.end = None;
        self.head = 0;
        for r in &mut self.ring {
            r.fill(0.)
        }
    }
    fn frame(&mut self, src: &mut impl Source, channels: usize) -> Option<()> {
        let center = self.position / self.to;
        while self.read <= center + (self.taps / 2) as u64 {
            if self.end.is_some_and(|n| center >= n) {
                return None;
            }
            for r in &mut self.ring[..channels] {
                let x = if self.end.is_some() {
                    0.
                } else {
                    src.next().unwrap_or_else(|| {
                        self.end = Some(self.read);
                        0.
                    })
                };
                r[self.head] = x;
                r[self.head + self.taps] = x;
            }
            self.read += 1;
            self.head = (self.head + 1) % self.taps;
        }
        if self.end.is_some_and(|n| center >= n) {
            return None;
        }
        let phase = ((self.position % self.to) * self.phases as u64 + self.to / 2) / self.to;
        let offset = phase as usize * self.taps;
        let kernel = &self.kernels[offset..offset + self.taps];
        for (v, r) in self.result.iter_mut().zip(&self.ring[..channels]) {
            *v = r[self.head..self.head + self.taps]
                .iter()
                .zip(kernel)
                .map(|(x, k)| x * k)
                .sum();
        }
        self.position += self.from;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;
    fn stage(
        samples: Vec<f32>,
        channels: u16,
        input: u32,
        output: u32,
        gain: f32,
    ) -> OutputStage<SamplesBuffer> {
        let src = SamplesBuffer::new(
            channels.try_into().unwrap(),
            input.try_into().unwrap(),
            samples,
        );
        OutputStage::new(
            src,
            output.try_into().unwrap(),
            Arc::new(Transport::new(gain, 0.)),
        )
    }
    #[test]
    fn gain_precedes_clipping_and_is_shared_by_both_channels() {
        let mut s = stage(vec![1.5, -1.5, 1.5, -1.5], 2, 48000, 48000, 0.25);
        assert!(s.converter.is_none());
        assert_eq!(s.next(), Some(0.375));
        s.control.volume.store(1f32.to_bits(), Ordering::Relaxed);
        assert_eq!(s.collect::<Vec<_>>(), [-0.375, 1., -1.]);
    }
    #[test]
    fn a_stopped_device_never_consumes_or_blocks_a_seek() {
        let mut output = stage(vec![0.25; 96000], 2, 48000, 48000, 1.);
        let control = output.control.clone();
        control.seek(0.25);
        control.seek(0.5);
        assert_eq!(output.next(), Some(0.25));
        assert_eq!(control.pending(), None);
        assert_eq!(
            f32::from_bits(control.position.load(Ordering::Relaxed)),
            0.5
        );
        control.disconnect();
        control.seek(0.75);
        assert!(output.by_ref().take(256).count() < 256);
        assert_eq!(control.pending(), Some(0.75));
    }

    #[test]
    fn device_clock_advances_in_source_time_after_resampled_seek() {
        let mut output = stage(vec![0.25; 88200], 2, 44100, 48000, 1.);
        output.control.seek(0.25);
        assert_eq!(output.by_ref().take(24000).count(), 24000);
        let seconds = f32::from_bits(output.control.position.load(Ordering::Relaxed));
        assert!((0.497..=0.5).contains(&seconds));
    }

    #[test]
    fn duration_channel_separation_and_seek() {
        let input: Vec<f32> = (0..4410).flat_map(|_| [0.25, 0.]).collect();
        let mut s = stage(input, 2, 44100, 48000, 1.);
        let head = s.by_ref().take(400).collect::<Vec<_>>();
        s.try_seek(Duration::ZERO).unwrap();
        let all = s.collect::<Vec<_>>();
        assert_eq!(all.len(), 9600);
        assert_eq!(head, all[..400]);
        assert!(all.iter().skip(1).step_by(2).all(|&x| x == 0.));
        assert!(
            all[160..9400]
                .iter()
                .step_by(2)
                .all(|x| (x - 0.25).abs() < 0.00001)
        );
        assert_eq!(stage(vec![], 1, 48000, 44100, 1.).count(), 0);
        assert_eq!(stage(vec![0.7], 1, 44100, 48000, 1.).count(), 2);
    }
    #[test]
    fn retains_treble_and_rejects_aliases() {
        for (input, hz, expected) in [(44100, 16000., 0.5), (96000, 33000., 0.)] {
            let wave = (0..input / 10)
                .map(|i| 0.5 * (std::f64::consts::TAU * hz * i as f64 / input as f64).sin() as f32)
                .collect();
            let a = stage(wave, 1, input, 48000, 1.).collect::<Vec<_>>();
            assert_eq!(a.len(), 4800);
            let rms = (a[300..4500].iter().map(|x| x * x).sum::<f32>() / 4200.).sqrt();
            assert!((rms * std::f32::consts::SQRT_2 - expected).abs() < 0.001);
        }
    }
}
