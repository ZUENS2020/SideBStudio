//! Optional preview of our own Slint render target. The desktop, other
//! windows and audio devices are never captured. Only in a Windows QA build.
use super::*;
use glow::HasContext;
use slint::{GraphicsAPI, RenderingState};
use std::sync::mpsc::{Receiver, sync_channel};

const FPS: u64 = 60;
type Sample = (u64, Vec<u8>);

fn encode(size: slint::PhysicalSize, frames: Receiver<Sample>, count: u64) {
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
            &format!("{}x{}", size.width, size.height),
            "-r",
            "60",
            "-i",
            "-",
            "-an",
            "-vf",
            "vflip",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "16",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(home().join("film.mp4"))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = ff.stdin.take().unwrap();
    let mut held: Option<Vec<u8>> = None;
    let mut written = 0;
    let mut record = std::fs::File::create(home().join("samples.csv")).unwrap();
    for (index, pixels) in frames {
        writeln!(record, "{index}").unwrap();
        while written < index {
            input.write_all(held.as_ref().unwrap_or(&pixels)).unwrap();
            written += 1;
        }
        held = Some(pixels);
    }
    let last = held.expect("Use an OpenGL test build for --gpu-preview");
    for _ in written..count {
        input.write_all(&last).unwrap();
    }
    drop(input);
    assert!(ff.wait().unwrap().success());
}
pub fn start(u: &Studio) {
    capture(u, MOVIE_FRAMES * 2);
    for n in 0..BAR_SECONDS * FPS {
        after(u, 1100 + n * 1000 / FPS, move |u| {
            material::preview_bar(u, n, FPS)
        });
    }
    for index in [0, 20, 166, 202, 237, 270, 282, 316, 350, 417, 448, 483] {
        after(u, 1100 + BAR_SECONDS * 1000 + index * 1000 / 30, move |u| {
            movie_action(u, index)
        })
    }
}

// Only the app's framebuffer is sampled. The UI thread never waits on
// FFmpeg and a static view needs just one initial redraw.
pub(super) fn capture(u: &Studio, count: u64) {
    let size = u.window().size();
    // Keep GL's default pack alignment and libx264's even dimensions.
    assert!(size.width.is_multiple_of(2) && size.height.is_multiple_of(2));
    let (tx, rx) = sync_channel::<Sample>(5);
    let encoder = std::thread::spawn(move || encode(size, rx, count));
    let gate = Rc::new(RefCell::new(Some(tx)));
    let publish = gate.clone();
    let mut gl = None;
    let mut previous = None;
    let start = Instant::now() + Duration::from_millis(1100);
    u.window()
        .set_rendering_notifier(move |state, api| {
            if matches!(state, RenderingState::RenderingTeardown) {
                gl = None;
                return;
            }
            if !matches!(state, RenderingState::AfterRendering) {
                return;
            }
            let Some(elapsed) = Instant::now().checked_duration_since(start) else {
                return;
            };
            let index = (elapsed.as_secs_f64() * FPS as f64) as u64;
            if previous == Some(index) || index >= count {
                return;
            }
            let sender = publish.borrow();
            let Some(tx) = sender.as_ref() else { return };
            let GraphicsAPI::NativeOpenGL { get_proc_address } = api else {
                return;
            };
            let mut pixels = vec![0u8; size.width as usize * size.height as usize * 4];
            // SAFETY: Slint makes this window's GL context current for the callback.
            // We never share it, keep pointers on the rendering thread, and check
            // client-memory packing before asking GL for width*height*4 bytes.
            unsafe {
                let gl = gl.get_or_insert_with(|| {
                    glow::Context::from_loader_function_cstr(get_proc_address)
                });
                for key in [
                    glow::PIXEL_PACK_BUFFER_BINDING,
                    glow::PACK_ROW_LENGTH,
                    glow::PACK_SKIP_PIXELS,
                    glow::PACK_SKIP_ROWS,
                ] {
                    assert_eq!(gl.get_parameter_i32(key), 0, "Unexpected OpenGL packing");
                }
                // The resize-safe child drawable can be taller than the
                // client area. Slint is anchored at its top-left, whereas
                // glReadPixels starts at the bottom-left.
                let mut viewport = [0; 4];
                gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
                let top = (viewport[3] - size.height as i32).max(0);
                gl.read_pixels(
                    0,
                    top,
                    size.width as i32,
                    size.height as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut pixels)),
                );
            }
            // Back pressure must never stall the UI. The encoder holds the last
            // sample for static scenes and any missed capture slots.
            if tx.try_send((index, pixels)).is_ok() {
                previous = Some(index);
            }
        })
        .unwrap();
    after(u, 1100, |u| u.window().request_redraw());
    after(u, 1100 + count * 1000 / FPS + 100, move |_| {
        gate.borrow_mut().take();
        encoder.join().unwrap();
        report();
        let _ = slint::quit_event_loop();
    })
}
