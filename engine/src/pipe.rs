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
                let n = if n % 2 == 1 {
                    if input.read_exact(&mut buf[n..n + 1]).is_err() {
                        break;
                    }
                    n + 1
                } else {
                    n
                };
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
        if &header[0..4] != b"SBA1"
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
    type Item = i16;
    fn next(&mut self) -> Option<i16> {
        if self.at >= self.buf.len() {
            self.buf = self.chunks.recv_timeout(Duration::from_secs(2)).ok()?;
            self.at = 0;
        }
        let s = i16::from_le_bytes([self.buf[self.at], self.buf[self.at + 1]]);
        self.at += 2;
        Some(s)
    }
}
impl Source for Pipe {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        self.channels
    }
    fn sample_rate(&self) -> u32 {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), SeekError> {
        let replacement = Self::spawn(self.plugin.clone(), &self.path, pos)
            .map_err(|e| SeekError::Other(Box::new(io::Error::other(e.to_string()))))?;
        *self = replacement;
        Ok(())
    }
}
