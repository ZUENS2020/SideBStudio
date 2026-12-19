//! Seekable, disk-backed read-ahead. No network operation owns the audio loader.
use crate::media::Result;
use sideb_engine::native::{MediaSource, Native};
use std::{
    io::{self, Read, Seek, SeekFrom, Write},
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
const LIMIT: u64 = 64 * 1024 * 1024;
#[derive(Clone, Default)]
pub(crate) struct Cancel(Arc<AtomicBool>);
impl Cancel {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Release)
    }
    pub fn check(&self) -> io::Result<()> {
        if self.0.load(Ordering::Acquire) {
            Err(io::Error::other("已取消播放"))
        } else {
            Ok(())
        }
    }
}
#[derive(Default)]
struct Progress {
    written: u64,
    length: Option<u64>,
    finished: bool,
    error: Option<String>,
}
struct Shared {
    data: Mutex<Progress>,
    updated: Condvar,
    cancel: Cancel,
    closed: AtomicBool,
}
struct Spool {
    shared: Arc<Shared>,
    file: std::fs::File,
    position: u64,
}
impl Spool {
    fn start<F, R>(cancel: Cancel, connect: F) -> Result<Self>
    where
        F: FnOnce() -> Result<(R, Option<u64>)> + Send + 'static,
        R: Read,
    {
        let mut output = tempfile::tempfile()?;
        // Both handles share the file cursor. Serialize each seek + I/O pair under data.
        let file = output.try_clone()?;
        let shared = Arc::new(Shared {
            data: Default::default(),
            updated: Condvar::new(),
            cancel,
            closed: AtomicBool::new(false),
        });
        let state = shared.clone();
        std::thread::Builder::new()
            .name("media-read-ahead".into())
            .spawn(move || {
                let result = (|| -> Result<()> {
                    state.cancel.check()?;
                    let (mut input, length) = connect()?;
                    if length.is_some_and(|n| n > LIMIT) {
                        return Err("音频超过缓冲上限".into());
                    }
                    state.data.lock().unwrap().length = length;
                    let mut buf = [0u8; 32768];
                    loop {
                        if state.closed.load(Ordering::Acquire) {
                            return Ok(());
                        }
                        state.cancel.check()?;
                        let n = input.read(&mut buf)?;
                        state.cancel.check()?;
                        let mut p = state.data.lock().unwrap();
                        if n == 0 {
                            if length.is_some_and(|size| size != p.written) {
                                return Err("音频传输不完整".into());
                            }
                            return Ok(());
                        }
                        if p.written + n as u64 > LIMIT {
                            return Err("音频超过缓冲上限".into());
                        }
                        output.seek(SeekFrom::Start(p.written))?;
                        output.write_all(&buf[..n])?;
                        p.written += n as u64;
                        state.updated.notify_one();
                    }
                })();
                let mut p = state.data.lock().unwrap();
                p.finished = true;
                p.error = result.err().map(|e| e.to_string());
                state.updated.notify_all();
            })?;
        Ok(Self {
            file,
            shared,
            position: 0,
        })
    }
}
impl Drop for Spool {
    fn drop(&mut self) {
        self.shared.closed.store(true, Ordering::Release)
    }
}
impl Read for Spool {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut p = self.shared.data.lock().unwrap();
        loop {
            self.shared.cancel.check()?;
            if let Some(err) = &p.error {
                return Err(io::Error::other(err.clone()));
            }
            if self.position < p.written {
                break;
            }
            if p.finished || p.length.is_some_and(|l| self.position >= l) {
                return Ok(0);
            }
            p = self
                .shared
                .updated
                .wait_timeout(p, Duration::from_millis(15))
                .unwrap()
                .0;
        }
        let max = buf.len().min((p.written - self.position) as usize);
        self.file.seek(SeekFrom::Start(self.position))?;
        let n = self.file.read(&mut buf[..max])?;
        self.position += n as u64;
        Ok(n)
    }
}
impl Seek for Spool {
    fn seek(&mut self, target: SeekFrom) -> io::Result<u64> {
        let offset = match target {
            SeekFrom::Start(pos) => Some(pos),
            SeekFrom::Current(d) => self.position.checked_add_signed(d),
            SeekFrom::End(d) => self.byte_len().and_then(|n| n.checked_add_signed(d)),
        };
        self.position = offset
            .filter(|n| *n <= LIMIT)
            .ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}
impl MediaSource for Spool {
    fn is_seekable(&self) -> bool {
        true
    }
    fn byte_len(&self) -> Option<u64> {
        let p = self.shared.data.lock().unwrap();
        p.length.or_else(|| p.finished.then_some(p.written))
    }
}
pub fn open(path: &str, cancel: Cancel) -> Result<Native> {
    cancel.check()?;
    if let Some((mount, key)) = crate::provider::split(path)
        && let Some(session) = crate::provider::session(mount)
        && let Some(file) = session.file(key)?
    {
        cancel.check()?;
        return Native::open(file);
    }
    let url_ref = path.to_owned();
    let token = cancel.clone();
    let input = Spool::start(cancel, move || {
        let response = crate::provider::media_response(&url_ref, &token)?;
        let len = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok()?.parse().ok());
        Ok((
            response
                .into_body()
                .into_with_config()
                .limit(LIMIT + 1)
                .reader(),
            len,
        ))
    })?;
    Native::open(input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    struct Delayed {
        first: io::Cursor<Vec<u8>>,
        release: mpsc::Receiver<()>,
    }
    impl Read for Delayed {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            let n = self.first.read(b)?;
            if n == 0 {
                let _ = self.release.recv_timeout(Duration::from_secs(3));
            }
            Ok(n)
        }
    }
    #[test]
    fn decoder_starts_with_tail_still_blocked() {
        let mut wav = Vec::from(*b"RIFF");
        wav.extend(192036u32.to_le_bytes());
        wav.extend(*b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(48000u32.to_le_bytes());
        wav.extend(96000u32.to_le_bytes());
        wav.extend([2, 0, 16, 0]);
        wav.extend(*b"data");
        wav.extend(192000u32.to_le_bytes());
        wav.resize(96044, 1);
        let (tx, rx) = mpsc::channel();
        let src = Spool::start(Cancel::default(), move || {
            Ok((
                Delayed {
                    first: io::Cursor::new(wav),
                    release: rx,
                },
                Some(192044),
            ))
        })
        .unwrap();
        let started = std::time::Instant::now();
        let mut native = Native::open(src).unwrap();
        assert!(native.next().unwrap() > 0.);
        println!("first PCM {:?}", started.elapsed());
        assert!(started.elapsed() < Duration::from_secs(1));
        tx.send(()).unwrap();
    }
    #[test]
    fn cancel_wakes_reader_even_if_server_stalls() {
        let (tx, rx) = mpsc::channel();
        let token = Cancel::default();
        let mut input = Spool::start(token.clone(), move || {
            Ok((
                Delayed {
                    first: io::Cursor::new(vec![1, 2, 3]),
                    release: rx,
                },
                None,
            ))
        })
        .unwrap();
        let mut buf = [0u8; 3];
        input.read_exact(&mut buf).unwrap();
        input.seek(SeekFrom::Start(0)).unwrap();
        input.read_exact(&mut buf).unwrap();
        assert_eq!(buf, [1, 2, 3]);
        let pending = std::thread::spawn(move || input.read(&mut buf));
        std::thread::sleep(Duration::from_millis(20));
        let now = std::time::Instant::now();
        token.stop();
        assert!(pending.join().unwrap().is_err());
        println!("cancel {:?}", now.elapsed());
        assert!(now.elapsed() < Duration::from_millis(200));
        drop(tx);
    }
}
