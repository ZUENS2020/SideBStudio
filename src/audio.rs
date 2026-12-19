mod online;
mod output;
use crate::media::*;
use output::OutputStage;
use rodio::{DeviceSinkBuilder, MixerDeviceSink as OutputStream, Player as Sink, Source};
use std::{
    sync::{
        Arc,
        atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering},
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
impl<S: Source<Item = f32>> Iterator for Eq<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let mut x = self.inner.next()?;
        if self.n.is_multiple_of(1024) {
            // A single relaxed store per block keeps visualization off the audio callback.
            self.level
                .store((self.energy / 1024.).sqrt().to_bits(), Ordering::Relaxed);
            self.energy = 0.;
            for i in 0..10 {
                let v = self.gains[i].load(Ordering::Relaxed);
                if self.prev[i] != v {
                    self.filters[i].configure(self.sample_rate().get() as f32, i, v);
                    self.prev[i] = v
                }
            }
            self.active = self.prev.iter().any(|v| *v != 0)
        }
        if self.active && self.channels().get() <= 2 {
            let c = self.n % self.channels().get() as usize;
            for filter in &mut self.filters {
                x = filter.run(x, c)
            }
        }
        self.energy += x * x;
        self.n = self.n.wrapping_add(1);
        Some(if x.is_finite() { x } else { 0. })
    }
}
impl<S: Source<Item = f32>> Source for Eq<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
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
    gap: Option<Arc<AtomicU64>>,
    volume: Arc<AtomicU32>,
    pub level: Arc<AtomicU32>,
    _stream: OutputStream,
}
use rodio::cpal::{
    default_host,
    traits::{DeviceTrait, HostTrait},
};
/// Persist opaque IDs where the host supplies them, but accept the display
/// names stored by older releases and backends without a stable device ID.
fn output_key(device: &rodio::cpal::Device, name: &str) -> String {
    device
        .id()
        .map(|v| format!("cpal:{v}"))
        .unwrap_or_else(|_| name.to_owned())
}

#[derive(Debug, PartialEq)]
pub struct Output {
    pub key: String,
    pub label: String,
    pub name: String,
}

fn identify(raw: impl IntoIterator<Item = (String, String)>) -> Vec<Output> {
    let mut seen = std::collections::HashSet::new();
    let mut list = raw
        .into_iter()
        .filter(|(id, _)| seen.insert(id.clone()))
        .collect::<Vec<_>>();
    // Give identically named endpoints deterministic, distinct labels.
    list.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut ordinal = 0;
    list.iter()
        .enumerate()
        .map(|(i, (key, name))| {
            ordinal = if i > 0 && list[i - 1].1 == *name {
                ordinal + 1
            } else {
                1
            };
            let label = if ordinal > 1 || list.get(i + 1).is_some_and(|r| r.1 == *name) {
                format!("{name} · {ordinal}")
            } else {
                name.clone()
            };
            Output {
                key: key.clone(),
                name: name.clone(),
                label,
            }
        })
        .collect()
}

pub fn outputs() -> Vec<Output> {
    identify(
        default_host()
            .output_devices()
            .into_iter()
            .flatten()
            .filter_map(|d| {
                let name = d.description().ok()?.name().to_owned();
                Some((output_key(&d, &name), name))
            }),
    )
}

#[test]
fn distinguish_matching_speaker_names() {
    let items = identify(
        [
            ("z", "扬声器"),
            ("z", "扬声器"),
            ("a", "扬声器"),
            ("c", "DAC"),
        ]
        .map(|(id, name)| (id.to_owned(), name.to_owned())),
    );
    assert_eq!(items.len(), 3);
    assert_eq!(items[0].label, "DAC");
    assert_eq!(items[1].key, "a");
    assert_eq!(items[1].label, "扬声器 · 1");
    assert_eq!(items[2].label, "扬声器 · 2");
}
impl Audio {
    pub(crate) fn elapsed(&self) -> f32 {
        let silence = self.gap.as_ref().map_or(0, |g| g.load(Ordering::Relaxed));
        self.sink
            .get_pos()
            .saturating_sub(Duration::from_nanos(silence))
            .as_secs_f32()
    }
    pub(crate) fn set_volume(&self, volume: f32) {
        self.volume
            .store(volume.clamp(0., 1.).to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn prepare(
        path: &str,
        pos: f32,
        vol: f32,
        gains: Gains,
        effect: Option<&str>,
        device: &str,
        transfer: Option<&crate::streaming::Cancel>,
    ) -> Result<Self> {
        let mut gap = None;
        let d: Box<dyn rodio::Source<Item = f32> + Send> = if let Some(cancel) = transfer {
            let clock = Arc::new(AtomicU64::new(0));
            gap = Some(clock.clone());
            let src = crate::streaming::open(path, cancel.clone())?;
            Box::new(online::Online::new(src, clock)?)
        } else {
            decoder(path)?
        };
        let chosen = if device.is_empty() {
            None
        } else {
            default_host().output_devices()?.find(|x| {
                if device.starts_with("cpal:") {
                    output_key(x, "") == device
                } else {
                    x.description().is_ok_and(|d| d.name() == device)
                }
            })
        };
        let mut stream = if let Some(o) = chosen {
            DeviceSinkBuilder::from_device(o)?.open_sink_or_fallback()?
        } else {
            DeviceSinkBuilder::open_default_sink()?
        };
        stream.log_on_drop(false);
        let sink = Sink::connect_new(stream.mixer());
        sink.pause();
        let volume = Arc::new(AtomicU32::new(vol.to_bits()));
        let rate = stream.config().sample_rate();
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
            sink.append(OutputStage::new(
                crate::fx::Filter::new(src, name)?,
                rate,
                volume.clone(),
            ))
        } else {
            sink.append(OutputStage::new(src, rate, volume.clone()));
        }
        Ok(Self {
            sink,
            gap,
            volume,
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

pub struct Open {
    pub(crate) transfer: Option<crate::streaming::Cancel>,
    pub ticket: u64,
    pub id: usize,
    pub pos: f32,
    pub path: String,
    pub gains: Gains,
    pub effect: Option<String>,
    pub device: String,
    pub old: Option<Audio>,
}
pub struct Ready {
    pub ticket: u64,
    pub id: usize,
    pub pos: f32,
    pub audio: std::result::Result<Audio, String>,
    pub warning: String,
}
impl Open {
    pub fn prepare(mut self) -> Ready {
        // Device teardown, worker startup, decoding, and initial seek all run
        // on the audio loader. Never play a stale completion, even briefly.
        drop(self.old.take());
        let open = |effect: Option<&str>| {
            Audio::prepare(
                &self.path,
                self.pos,
                0.,
                self.gains.clone(),
                effect,
                &self.device,
                self.transfer.as_ref(),
            )
        };
        let mut warning = String::new();
        let audio = match open(self.effect.as_deref()) {
            Err(e) if self.effect.is_some() => {
                warning = format!("VST3 已旁路 / {e}");
                open(None)
            }
            r => r,
        }
        .map_err(|e| e.to_string());
        Ready {
            ticket: self.ticket,
            id: self.id,
            pos: self.pos,
            audio,
            warning,
        }
    }
}
