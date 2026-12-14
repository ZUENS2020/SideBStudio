//! Optional local FFmpeg decoder. No file conversion, no network protocols.
use rodio::{Source, source::SeekError};
use std::{
    io::{self, BufRead, BufReader, Read},
    os::windows::process::CommandExt,
    process::{Child, ChildStdout, Command, Stdio},
    time::Duration,
};
pub struct Pipe {
    path: String,
    child: Child,
    bytes: BufReader<ChildStdout>,
}
impl Pipe {
    pub fn spawn(path: &str, pos: Duration) -> io::Result<Self> {
        let mut child = Command::new("ffmpeg.exe")
            .creation_flags(0x08000000)
            .args([
                "-nostdin",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-ss",
                &pos.as_secs_f64().to_string(),
                "-i",
                path,
                "-vn",
                "-map",
                "0:a:0",
                "-ac",
                "2",
                "-ar",
                "48000",
                "-f",
                "s16le",
                "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let bytes = BufReader::new(child.stdout.take().unwrap());
        let mut output = Self {
            path: path.into(),
            child,
            bytes,
        };
        if output.bytes.fill_buf()?.is_empty() {
            return Err(io::Error::other("FFmpeg cannot decode this file"));
        }
        Ok(output)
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
        let mut b = [0; 2];
        self.bytes.read_exact(&mut b).ok()?;
        Some(i16::from_le_bytes(b))
    }
}
impl Source for Pipe {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        48000
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        *self = Self::spawn(&self.path, pos).map_err(|e| SeekError::Other(Box::new(e)))?;
        Ok(())
    }
}
pub fn duration(path: &str) -> f32 {
    Command::new("ffprobe.exe")
        .creation_flags(0x08000000)
        .args([
            "-v",
            "error",
            "-protocol_whitelist",
            "file,pipe",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
            path,
        ])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<f32>()
                .ok()
        })
        .filter(|x| x.is_finite() && *x > 0.)
        .unwrap_or(0.)
}
