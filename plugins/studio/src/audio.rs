use crate::media::*;
use rodio::{OutputStream, Sink, Source};
use std::{
    sync::{
        Arc,
        atomic::{AtomicI32, AtomicU32, Ordering},
    },
    time::Duration,
};
pub type Gains = Arc<[AtomicI32; 10]>;
#[derive(Default, Clone, Copy)]
struct Peak {
    b: [f32; 5],
    z: [[f32; 2]; 2],
}
impl Peak {
    fn configure(&mut self, rate: f32, index: usize, db: i32) {
        let f = 31.25 * (1 << index) as f32;
        if db == 0 || f >= rate * 0.49 {
            *self = Self::default();
            return;
        }
        let (sn, cs) = (std::f32::consts::TAU * f / rate).sin_cos();
        let a = 10f32.powf(db as f32 / 40.);
        let alpha = sn / 2.8;
        let k = 1. / (1. + alpha / a);
        self.b = [
            (1. + alpha * a) * k,
            -2. * cs * k,
            (1. - alpha * a) * k,
            2. * cs * k,
            -(1. - alpha / a) * k,
        ];
    }
    fn run(&mut self, x: f32, c: usize) -> f32 {
        let [a, b, d, e, f] = self.b;
        if a == 0. {
            return x;
        }
        let z = &mut self.z[c];
        let y = a * x + z[0];
        z[0] = b * x + e * y + z[1];
        z[1] = d * x + f * y;
        y
    }
}
struct Eq<S> {
    inner: S,
    gains: Gains,
    prev: [i32; 10],
    filters: [Peak; 10],
    n: usize,
    active: bool,
    energy: f32,
    level: Arc<AtomicU32>,
}
impl<S: Source<Item = i16>> Iterator for Eq<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let mut x = self.inner.next()? as f32 / 32768.;
        if self.n % 1024 == 0 {
            // A single relaxed store per block keeps visualization off the audio callback.
            self.level
                .store((self.energy / 1024.).sqrt().to_bits(), Ordering::Relaxed);
            self.energy = 0.;
            for i in 0..10 {
                let v = self.gains[i].load(Ordering::Relaxed);
                if self.prev[i] != v {
                    self.filters[i].configure(self.sample_rate() as f32, i, v);
                    self.prev[i] = v
                }
            }
            self.active = self.prev.iter().any(|v| *v != 0)
        }
        if self.active && self.channels() <= 2 {
            let c = self.n % self.channels() as usize;
            for filter in &mut self.filters {
                x = filter.run(x, c)
            }
        }
        self.energy += x * x;
        self.n = self.n.wrapping_add(1);
        Some(x.clamp(-1., 1.))
    }
}
impl<S: Source<Item = i16>> Source for Eq<S> {
    fn current_frame_len(&self) -> Option<usize> {
        self.inner.current_frame_len()
    }
    fn channels(&self) -> u16 {
        self.inner.channels()
    }
    fn sample_rate(&self) -> u32 {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)?;
        self.energy = 0.;
        self.n = 0;
        self.filters = Default::default();
        self.prev = [0; 10];
        Ok(())
    }
}
pub struct Audio {
    pub sink: Sink,
    pub level: Arc<AtomicU32>,
    _stream: OutputStream,
}
use rodio::cpal::{
    default_host,
    traits::{DeviceTrait, HostTrait},
};
pub fn outputs() -> Vec<String> {
    default_host()
        .output_devices()
        .into_iter()
        .flatten()
        .filter_map(|d| d.name().ok())
        .collect()
}
impl Audio {
    pub fn start(
        path: &str,
        pos: f32,
        vol: f32,
        gains: Gains,
        effect: Option<&str>,
        device: &str,
    ) -> Result<Self> {
        let d = decoder(path)?;
        let chosen = if device.is_empty() {
            None
        } else {
            default_host()
                .output_devices()?
                .find(|x| x.name().ok().as_deref() == Some(device))
        };
        let (stream, handle) = if let Some(o) = chosen {
            OutputStream::try_from_device(&o)?
        } else {
            OutputStream::try_default()?
        };
        let sink = Sink::try_new(&handle)?;
        sink.set_volume(vol);
        let level = Arc::new(AtomicU32::new(0));
        let mut src = Eq {
            level: level.clone(),
            energy: 0.,
            inner: d,
            gains,
            prev: [0; 10],
            filters: Default::default(),
            n: 0,
            active: false,
        };
        if pos > 0. {
            src.try_seek(Duration::from_secs_f32(pos))?;
        }
        if let Some(name) = effect {
            sink.append(crate::fx::Filter::new(src, name)?)
        } else {
            sink.append(src);
        }
        Ok(Self {
            sink,
            level,
            _stream: stream,
        })
    }
}
#[test]
fn flat_and_boost() {
    let mut p = Peak::default();
    assert_eq!(p.run(0.4, 0), 0.4);
    p.configure(48000., 5, 6);
    let mut peak = 0f32;
    for i in 0..4800 {
        let s = (i as f32 * std::f32::consts::TAU / 48.).sin();
        peak = peak.max(p.run(s, 0).abs());
        assert_eq!(p.run(0., 1), 0.)
    }
    assert!((1.95..2.05).contains(&peak))
}
