//! Optional PCM worker transport. Source workers preserve their own sample
//! rate and channel count. Failure or timeout is local to a single stream.
use crate::{media::Result, plugins::Plugin};
use rodio::{Source, source::SeekError};
use std::{
    io::{self, Read},
    process::{Child, Stdio},
    sync::mpsc,
    time::Duration,
};

pub struct Pipe {
    plugin: Plugin,
    path: String,
    child: Child,
    rate: u32,
    channels: u16,
    chunks: mpsc::Receiver<Vec<u8>>,
    buf: Vec<u8>,
    at: usize,
}
impl Pipe {
    pub fn spawn(plugin: Plugin, path: &str, pos: Duration) -> Result<Self> {
        let mut child = plugin
            .command()?
            .arg("decode")
            .arg(path)
            .arg(pos.as_millis().to_string())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut input = child.stdout.take().unwrap();
        let (send, chunks) = mpsc::sync_channel(4);
        std::thread::spawn(move || {
            let mut header = [0u8; 10];
            if input.read_exact(&mut header).is_err() || send.send(header.to_vec()).is_err() {
                return;
            }
            let mut buf = [0u8; 16384];
            while let Ok(n) = input.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let aligned = n.next_multiple_of(4);
                if input.read_exact(&mut buf[n..aligned]).is_err() {
                    break;
                }
                let n = aligned;
                if send.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let mut pipe = Self {
            plugin,
            path: path.to_owned(),
            child,
            chunks,
            rate: 0,
            channels: 0,
            buf: vec![],
            at: 0,
        };
        let header = pipe
            .chunks
            .recv_timeout(Duration::from_secs(6))
            .map_err(|_| "无法启动解码器")?;
        pipe.rate = u32::from_le_bytes(header[4..8].try_into().unwrap());
        pipe.channels = u16::from_le_bytes(header[8..10].try_into().unwrap());
        if &header[0..4] != b"SBA2"
            || !(1..=16).contains(&pipe.channels)
            || !(1000..=768000).contains(&pipe.rate)
        {
            return Err("解码器输出无效".into());
        }
        pipe.buf = pipe
            .chunks
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "没有收到音频数据")?;
        Ok(pipe)
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
impl Iterator for Pipe {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.at >= self.buf.len() {
            self.buf = self.chunks.recv_timeout(Duration::from_secs(2)).ok()?;
            self.at = 0;
        }
        let s = f32::from_le_bytes(self.buf[self.at..self.at + 4].try_into().unwrap());
        self.at += 4;
        Some(if s.is_finite() { s.clamp(-1., 1.) } else { 0. })
    }
}
impl Source for Pipe {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        rodio::ChannelCount::new(self.channels).unwrap()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        rodio::SampleRate::new(self.rate).unwrap()
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), SeekError> {
        let replacement = Self::spawn(self.plugin.clone(), &self.path, pos)
            .map_err(|e| SeekError::Other(std::sync::Arc::new(io::Error::other(e.to_string()))))?;
        *self = replacement;
        Ok(())
    }
}
