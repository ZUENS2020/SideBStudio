#[cfg(windows)]
mod endpoint;
mod online;
mod output;
mod transport;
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
use transport::{Transport, Watchdog};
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
    control: Arc<Transport>,
    watchdog: Watchdog,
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
    pub(crate) fn position(&self) -> f32 {
        if let Some(target) = self.control.pending() {
            return target;
        }
        let silence = self.gap.as_ref().map_or(0, |g| g.load(Ordering::Relaxed));
        let pos = f32::from_bits(self.control.position.load(Ordering::Relaxed));
        (pos - Duration::from_nanos(silence).as_secs_f32()).max(0.)
    }

    #[cfg(feature = "view-tests")]
    pub fn simulate_disconnect(&self) {
        self.control
            .stream_error(rodio::cpal::StreamError::DeviceNotAvailable);
    }

    pub(crate) fn disconnected(&self) -> bool {
        self.control.disconnected()
    }

    pub(crate) fn check_progress(&mut self) {
        if self.sink.is_paused() {
            self.watchdog = Watchdog::default();
        } else if self.watchdog.stalled(
            self.control.position.load(Ordering::Relaxed),
            std::time::Instant::now(),
        ) {
            self.control.disconnect();
        }
    }

    pub(crate) fn seek(&self, pos: f32) {
        self.control.seek(pos);
    }

    pub(crate) fn seek_failed(&self) -> bool {
        self.control.seek_failed.swap(false, Ordering::Acquire)
    }
    pub(crate) fn set_volume(&self, volume: f32) {
        self.control
            .volume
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
        let host = default_host();
        let chosen = if device.is_empty() {
            host.default_output_device()
        } else {
            host.output_devices()?.find(|x| {
                if device.starts_with("cpal:") {
                    output_key(x, "") == device
                } else {
                    x.description().is_ok_and(|d| d.name() == device)
                }
            })
        }
        .ok_or("音频输出不可用，请连接设备或在设置中选择其他输出")?;
        // A configuration fallback on this endpoint is safe. Switching to a
        // different speaker without an explicit user action is not.
        let control = Arc::new(Transport::new(vol, pos));
        #[cfg(windows)]
        endpoint::watch(&chosen, device.is_empty(), &control);
        let errors = control.clone();
        let mut stream = DeviceSinkBuilder::from_device(chosen)?
            .with_error_callback(move |err| errors.stream_error(err))
            .open_sink_or_fallback()?;
        stream.log_on_drop(false);
        let sink = Sink::connect_new(stream.mixer());
        sink.pause();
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
                control.clone(),
            ))
        } else {
            sink.append(OutputStage::new(src, rate, control.clone()));
        }
        Ok(Self {
            sink,
            gap,
            control,
            watchdog: Watchdog::default(),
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

// Run against a generated local fixture. Only the test stream is muted.
// Inject the same error as WASAPI without changing a system endpoint.
#[cfg(test)]
#[test]
#[ignore = "requires an audio endpoint and SIDEB_AUDIO_FIXTURE"]
fn disconnect_during_playback_and_seek() -> Result<()> {
    use crate::deck::{Deck, Session};
    use rodio::cpal::StreamError;
    use std::thread::sleep;

    let path = std::env::var("SIDEB_AUDIO_FIXTURE")?;
    let mut deck = Deck::load(rusqlite::Connection::open_in_memory()?);
    deck.install(vec![
        track(&path),
        Track {
            path: "next.mp3".into(),
            ..Default::default()
        },
    ]);
    deck.s.queue = vec![0, 1];
    deck.s.cursor = 0;
    deck.s.volume = 0.;
    deck.s.mode = 1;

    let wait = |deck: &mut Deck| -> Result<()> {
        let start = deck.s.pos;
        for _ in 0..80 {
            sleep(Duration::from_millis(25));
            deck.tick()?;
            if deck.s.pos > start + 0.15 {
                return Ok(());
            }
        }
        Err("playback failed to advance".into())
    };
    deck.toggle()?;
    wait(&mut deck)?;
    let first = deck.s.pos;
    let control = deck.audio.as_ref().unwrap().control.clone();
    control.stream_error(StreamError::DeviceNotAvailable);
    sleep(Duration::from_millis(100));
    deck.tick()?;
    assert!(!deck.playing() && deck.audio.is_none());
    assert!(deck.s.pos >= first && deck.s.pos < first + 0.2);
    assert_eq!(deck.current(), Some(0));
    let json: String = deck
        .db
        .query_row("SELECT v FROM kv WHERE k='session'", [], |row| row.get(0))?;
    let saved: Session = serde_json::from_str(&json)?;
    assert_eq!(saved.pos, deck.s.pos);
    assert_eq!(saved.queue, deck.s.queue);
    deck.toggle()?;
    control.stream_error(StreamError::StreamInvalidated);
    wait(&mut deck)?;
    assert!(deck.playing());
    assert_eq!(deck.s.counts.get(&0), Some(&1));

    // Queue a seek while the old callback can no longer deliver a reply.
    #[cfg(windows)]
    endpoint::simulate_route_change()?;
    #[cfg(not(windows))]
    deck.audio.as_ref().unwrap().control.disconnect();
    sleep(Duration::from_millis(100));
    deck.seek(0.4)?;
    let goal = deck.tracks[0].seconds * 0.4;
    assert!(!deck.playing());
    assert_eq!(deck.s.pos, goal);
    deck.toggle()?;
    wait(&mut deck)?;
    assert!((deck.s.pos - goal).abs() < 0.6);
    deck.toggle()?;
    deck.seek(0.5)?;
    assert!(!deck.playing());
    let target = deck.s.pos;
    deck.toggle()?;
    wait(&mut deck)?;
    assert!((deck.s.pos - target).abs() < 0.6);
    assert_eq!(deck.s.counts.get(&0), Some(&1));
    // An endpoint explicitly chosen by ID must not fall through to speakers.
    deck.toggle()?;
    deck.audio.as_ref().unwrap().control.disconnect();
    assert!(deck.pause_on_disconnect());
    let saved_position = deck.s.pos;
    deck.s.device = "cpal:missing-test-endpoint".into();
    assert!(deck.toggle().is_err());
    assert!(!deck.playing());
    assert_eq!(deck.s.pos, saved_position);
    deck.s.device.clear();
    deck.toggle()?;
    wait(&mut deck)?;
    assert_eq!(deck.s.counts.get(&0), Some(&1));
    Ok(())
}
