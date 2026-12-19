//! Window-only recording. Geometry, cover cache and events are the production ones.
//! The encoder pads the changing viewport on the right. No desktop pixels or audio.
use super::*;
use std::sync::mpsc::{SyncSender, sync_channel};

const WIDTH: usize = 1540;
const HEIGHT: usize = 876;
const FRAMES: u64 = 168;
type Frame = SharedPixelBuffer<slint::Rgba8Pixel>;

pub(super) fn run(u: &Studio) {
    assert!(home().join("test-ui.flag").is_file());
    load_root(u, false);
    until(u, 240, indexed, |u| {
        dispatch(u, "nav", 7);
        after(u, 750, record_resize);
    });
}

fn record_resize(u: &Studio) {
    assert!(u.get_albums().row_count() >= 10);
    assert!(u.get_inline_blocks().row_count() == 0);
    let (tx, rx) = sync_channel::<Frame>(5);
    let encoder = std::thread::spawn(move || {
        let mut ff = side_b::platform::command("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-s",
                &format!("{WIDTH}x{HEIGHT}"),
                "-r",
                "30",
                "-i",
                "-",
                "-an",
                "-c:v",
                "libx264",
                "-threads",
                "3",
                "-preset",
                "veryfast",
                "-crf",
                "15",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
            ])
            .arg(home().join("resize.mp4"))
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut padded = vec![210u8; WIDTH * HEIGHT * 4];
        for frame in rx {
            assert_eq!(frame.height() as usize, HEIGHT);
            let row = frame.width() as usize * 4;
            for (src, dst) in frame
                .as_bytes()
                .chunks_exact(row)
                .zip(padded.as_chunks_mut::<{ WIDTH * 4 }>().0.iter_mut())
            {
                dst[..row].copy_from_slice(src);
                dst[row..].fill(210);
            }
            ff.stdin.as_mut().unwrap().write_all(&padded).unwrap();
        }
        assert!(ff.wait().unwrap().success());
    });
    let mut csv = std::fs::File::create(home().join("resize.csv")).unwrap();
    writeln!(csv, "frame,ms,width,columns,picks,cover,tile").unwrap();
    let state = Recording {
        tx,
        encoder,
        csv,
        start: Instant::now(),
    };
    state.next(u, 0);
}

struct Recording {
    tx: SyncSender<Frame>,
    encoder: std::thread::JoinHandle<()>,
    csv: std::fs::File,
    start: Instant,
}

impl Recording {
    fn next(self, u: &Studio, n: u64) {
        let sweep = ((n as f32 - 12.) / 64.).clamp(0., 2.);
        let width = (1230. + 150. * (1. - (sweep * std::f32::consts::PI).cos())).round();
        u.window()
            .set_size(slint::PhysicalSize::new(width as u32, HEIGHT as u32));
        after(u, 14, move |u| self.sample(u, n));
    }
    fn sample(mut self, u: &Studio, n: u64) {
        let frame = u.window().take_snapshot().unwrap();
        assert_eq!(u.get_browser(), 12);
        assert_eq!(u.get_target_tile(), 160.);
        assert_eq!(u.get_home_card_height(), 205.);
        writeln!(
            self.csv,
            "{n},{},{},{},{},{},{}",
            self.start.elapsed().as_millis(),
            frame.width(),
            u.get_columns(),
            u.get_home_cols(),
            u.get_home_card_height(),
            u.get_target_tile()
        )
        .unwrap();
        self.tx.send(frame).unwrap();
        if n + 1 < FRAMES {
            let due = Duration::from_millis((n + 1) * 1000 / 30);
            let wait = due.saturating_sub(self.start.elapsed()).as_millis() as u64;
            after(u, wait, move |u| self.next(u, n + 1));
        } else {
            drop(self.tx);
            self.encoder.join().unwrap();
            complete();
        }
    }
}
