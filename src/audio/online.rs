//! Keep HTTP stalls, seeks and disk reads off the device callback. The decoder
//! owns a small pool of interleaved, whole-frame blocks. No sample conversion.
use crate::media::Result;
use rodio::{ChannelCount, SampleRate, Source, source::SeekError};
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    time::Duration,
};
const FRAMES: usize = 1024;
const BLOCKS: usize = 4;
#[derive(Debug)]
struct Block {
    epoch: u64,
    data: Vec<f32>,
}
pub(super) struct Online {
    block: Block,
    index: usize,
    free: SyncSender<Block>,
    ready: Receiver<Block>,
    seeks: mpsc::Sender<(u64, Duration)>,
    epoch: u64,
    channels: ChannelCount,
    rate: SampleRate,
    duration: Option<Duration>,
    silence: usize,
    gap: Arc<AtomicU64>,
}
impl Online {
    pub(super) fn new(
        mut decoder: impl Source + Send + 'static,
        gap: Arc<AtomicU64>,
    ) -> Result<Self> {
        let channels = decoder.channels();
        let rate = decoder.sample_rate();
        let duration = decoder.total_duration();
        let samples = FRAMES * channels.get() as usize;
        let (free, pool) = mpsc::sync_channel::<Block>(BLOCKS);
        let (send, ready) = mpsc::sync_channel(BLOCKS);
        let (seeks, requests) = mpsc::channel();
        for _ in 0..BLOCKS {
            free.send(Block {
                epoch: 0,
                data: Vec::with_capacity(samples),
            })
            .unwrap();
        }
        std::thread::Builder::new()
            .name("source-decode".into())
            .spawn(move || {
                let mut epoch = 0;
                while let Ok(mut block) = pool.recv() {
                    if let Some((generation, pos)) = requests.try_iter().last() {
                        epoch = generation;
                        if decoder.try_seek(pos).is_err() {
                            break;
                        }
                    }
                    block.epoch = epoch;
                    block.data.clear();
                    block.data.extend(decoder.by_ref().take(samples));
                    if send.send(block).is_err() {
                        break;
                    }
                }
            })?;
        let block = ready.recv().map_err(|_| "解码线程已退出")?;
        if block.data.is_empty() {
            return Err("没有可播放的音频".into());
        }
        Ok(Self {
            block,
            index: 0,
            free,
            ready,
            seeks,
            epoch: 0,
            channels,
            rate,
            duration,
            silence: 0,
            gap,
        })
    }
}
impl Iterator for Online {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.silence > 0 {
            self.silence -= 1;
            return Some(0.);
        }
        while self.index >= self.block.data.len() {
            match self.ready.try_recv() {
                Ok(next) => {
                    let old = std::mem::replace(&mut self.block, next);
                    let _ = self.free.try_send(old);
                    if self.block.epoch != self.epoch {
                        self.index = self.block.data.len();
                        continue;
                    }
                    if self.block.data.is_empty() {
                        return None;
                    }
                    self.index = 0;
                }
                Err(TryRecvError::Disconnected) => return None,
                Err(TryRecvError::Empty) => {
                    self.silence = 32 * self.channels.get() as usize - 1;
                    self.gap
                        .fetch_add(32_000_000_000 / self.rate.get() as u64, Ordering::Relaxed);
                    return Some(0.);
                }
            }
        }
        let sample = self.block.data[self.index];
        self.index += 1;
        Some(sample)
    }
}
impl Source for Online {
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn total_duration(&self) -> Option<Duration> {
        self.duration
    }
    fn try_seek(&mut self, pos: Duration) -> std::result::Result<(), SeekError> {
        let next = self.epoch.wrapping_add(1);
        self.seeks
            .send((next, pos))
            .map_err(|_| SeekError::Other(Arc::new(std::io::Error::other("解码线程已退出"))))?;
        self.epoch = next;
        self.index = self.block.data.len();
        self.silence = 0;
        self.gap.store(0, Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn stereo_is_bit_exact_and_seek_discards_buffered_blocks() {
    use rodio::buffer::SamplesBuffer;
    let data = (0..48000)
        .map(|i| (i as f32 + 1.) / 48000.)
        .collect::<Vec<_>>();
    let source = SamplesBuffer::new(
        2.try_into().unwrap(),
        48000.try_into().unwrap(),
        data.clone(),
    );
    let mut output = Online::new(source, Arc::default()).unwrap();
    for chunk in data[..6144].chunks(2048) {
        let next = output
            .by_ref()
            .filter(|n| *n != 0.)
            .take(chunk.len())
            .collect::<Vec<_>>();
        assert_eq!(chunk, next);
    }
    output.try_seek(Duration::from_millis(250)).unwrap();
    assert_eq!(output.find(|x| *x != 0.), Some(data[24000]));
}
