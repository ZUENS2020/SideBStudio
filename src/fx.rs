//! Optional external stereo effects. Never load a third-party DLL in the player.
//! Bounded pipe round trip per block. Late/failed processors permanently bypass this track.
use crate::plugins::Kind;
use crate::{media::Result, platform::home};
use rodio::{Source, source::SeekError};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Stdio},
    sync::mpsc,
    time::Duration,
};
pub fn catalog() -> Vec<String> {
    if !crate::plugins::has(Kind::Effects) {
        return vec![];
    }
    let mut result: Vec<_> = std::fs::read_dir(home().join("effects"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|s| s.to_lowercase().ends_with(".vst3"))
        .collect();
    result.sort();
    result
}
fn binary(name: &str) -> PathBuf {
    let root = home().join("effects").join(name);
    if root.is_dir() {
        root.join("Contents/x86_64-win").join(name)
    } else {
        root
    }
}
type Block = [u8; 4096];
struct Worker {
    tx: mpsc::SyncSender<Block>,
    rx: mpsc::Receiver<Block>,
}
fn spawn(path: &Path, rate: u32) -> Result<(Child, ChildStdin)> {
    let plugin = crate::plugins::by_kind(Kind::Effects).ok_or("未启用效果器宿主")?;
    let mut child = plugin
        .command()?
        .args(["fx", "stereo"])
        .arg(plugin.dir.join("side-b-fx.exe"))
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    input.write_all(&rate.to_le_bytes())?;
    let params = std::fs::read(path.with_extension("json"))
        .ok()
        .and_then(|data| serde_json::from_slice::<std::collections::BTreeMap<u32, f32>>(&data).ok())
        .unwrap_or_default();
    input.write_all(&(params.len() as u32).to_le_bytes())?;
    for (id, v) in params {
        input.write_all(&id.to_le_bytes())?;
        input.write_all(&v.clamp(0., 1.).to_le_bytes())?;
    }
    Ok((child, input))
}
impl Worker {
    fn new(name: &str, rate: u32) -> Result<Self> {
        if !catalog().iter().any(|x| x == name) {
            return Err("VST3 unavailable".into());
        }
        let (mut child, input) = spawn(&binary(name), rate)?;
        let mut output = child.stdout.take().unwrap();
        let (tx, blocks) = mpsc::sync_channel::<Block>(1);
        let (out, rx) = mpsc::sync_channel(1);
        let (ready, check) = mpsc::channel();
        // Separate writer so closing the stream also ends an unresponsive worker.
        std::thread::spawn(move || {
            let mut input = input;
            while let Ok(bytes) = blocks.recv() {
                if input.write_all(&bytes).is_err() {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            let mut header = [0; 4];
            if output.read_exact(&mut header).is_ok() && header == *b"SBF1" {
                let _ = ready.send(());
                let mut data = [0; 4096];
                while output.read_exact(&mut data).is_ok() {
                    if out.send(data).is_err() {
                        break;
                    }
                }
            }
            drop(output);
            let _ = child.wait();
        });
        check.recv_timeout(Duration::from_secs(3))?;
        Ok(Self { tx, rx })
    }
}
pub struct Filter<S> {
    src: S,
    worker: Option<Worker>,
    input: Block,
    output: Block,
    at: usize,
}
impl<S: Source<Item = f32>> Filter<S> {
    pub fn new(src: S, name: &str) -> Result<Self> {
        if src.channels().get() != 2 {
            return Err("VST3 requires stereo".into());
        }
        let worker = Worker::new(name, src.sample_rate().get())?;
        Ok(Self {
            src,
            worker: Some(worker),
            input: [0; 4096],
            output: [0; 4096],
            at: 0,
        })
    }
}
impl<S: Source<Item = f32>> Iterator for Filter<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.at == 0 && self.worker.is_none() {
            return self.src.next();
        }
        if self.at == 0 {
            let mut n = 0;
            for (i, chunk) in self.input.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let value = self.src.next();
                if value.is_some() {
                    n = i + 1
                }
                chunk.copy_from_slice(&value.unwrap_or(0.).to_le_bytes())
            }
            if n == 0 {
                return None;
            }
            // Bound the response budget well below one 512-frame block at 48 kHz.
            let w = self.worker.as_ref().unwrap();
            let response =
                w.tx.try_send(self.input)
                    .ok()
                    .and_then(|_| w.rx.recv_timeout(Duration::from_millis(3)).ok());
            if let Some(bytes) = response {
                self.output = bytes
            } else {
                self.output = self.input;
                self.worker = None;
            }
            self.at = 4096;
        }
        let i = 4096 - self.at;
        self.at -= 4;
        let x = f32::from_le_bytes(self.output[i..i + 4].try_into().unwrap());
        Some(if x.is_finite() { x.clamp(-8., 8.) } else { 0. })
    }
}
impl<S: Source<Item = f32>> Source for Filter<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.src.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.src.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.src.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), SeekError> {
        self.at = 0;
        self.src.try_seek(pos)
    }
}
