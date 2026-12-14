use crate::Studio;
use image::{RgbImage, imageops};
use slint::{ComponentHandle, Image, SharedPixelBuffer, Timer, TimerMode};
use std::time::Duration;
thread_local! {static REFRESH:Timer=Timer::default();}

pub fn tint(u: &Studio) {
    let Some(p) = u.get_cover().to_rgb8() else {
        u.set_ambient(Image::default());
        return;
    };
    let src = RgbImage::from_raw(p.width(), p.height(), p.as_bytes().to_vec()).unwrap();
    let blur = imageops::blur(&imageops::thumbnail(&src, 48, 48), 5.);
    u.set_ambient(Image::from_rgb8(SharedPixelBuffer::clone_from_slice(
        blur.as_raw(),
        48,
        48,
    )));
}
pub fn schedule(u: &Studio) {
    if u.get_page() == 2 {
        crate::listen::request(u);
        return;
    }
    REFRESH.with(|t| {
        if t.running() {
            return;
        }
        let w = u.as_weak();
        t.start(
            TimerMode::SingleShot,
            Duration::from_millis(75),
            move || {
                if let Some(u) = w.upgrade() {
                    refresh(&u)
                }
            },
        );
    });
}
pub fn refresh(u: &Studio) {
    if !u.window().is_visible()
        || matches!(u.get_page(), 2 | 4)
        || u.get_drawer()
        || u.get_create()
        || u.get_panel()
    {
        return;
    }
    capture(u, Layer::Dock)
}
#[derive(Copy, Clone, PartialEq)]
pub enum Layer {
    Dock,
    Menu,
    Queue,
}
pub fn capture(u: &Studio, layer: Layer) {
    let popup = layer != Layer::Dock;
    let night = layer == Layer::Menu || layer == Layer::Queue && u.get_page() == 2;
    u.set_queue_sampling(layer == Layer::Queue);
    u.set_sampling(true);
    let shot = u.window().take_snapshot();
    u.set_sampling(false);
    u.set_queue_sampling(false);
    let Ok(p) = shot else { return };
    let scale = u.window().scale_factor();
    let [x, y, w, h] = (if layer == Layer::Queue {
        [
            u.get_queue_left(),
            u.get_queue_top(),
            u.get_queue_width(),
            u.get_queue_height(),
        ]
    } else if popup {
        [
            u.get_popup_left(),
            u.get_popup_top(),
            u.get_popup_width(),
            u.get_popup_height(),
        ]
    } else {
        [u.get_lens_left(), u.get_lens_top(), u.get_lens_width(), 72.]
    })
    .map(|v| (v * scale).round() as u32);
    if w < 12 || h < 12 || x + w > p.width() || y + h > p.height() {
        return;
    }
    let mut crop = RgbImage::new(w, h);
    for (i, j, pix) in crop.enumerate_pixels_mut() {
        let k = ((y + j) * p.width() + x + i) as usize * 4;
        pix.0.copy_from_slice(&p.as_bytes()[k..k + 3]);
    }
    let blur = imageops::blur(
        &imageops::thumbnail(&crop, w / 4, h / 4),
        if layer == Layer::Queue { 5.6 } else { 2.6 },
    );
    let radius = match layer {
        Layer::Queue => 26. * scale,
        Layer::Menu => 32. * scale,
        Layer::Dock => h as f32 / 2.,
    };
    for (i, j, pix) in crop.enumerate_pixels_mut() {
        let (a, b) = (i as f32, j as f32);
        let dx = a - a.clamp(radius, w as f32 - radius);
        let dy = b - b.clamp(radius, h as f32 - radius);
        let edge = ((dx * dx + dy * dy).sqrt() / radius).min(1.);
        let bend = edge.powi(5) * 0.45;
        let sx = ((a - dx * bend) * 0.25) as u32;
        let sy = ((b - dy * bend) * 0.25) as u32;
        let sample = blur.get_pixel(sx.min(blur.width() - 1), sy.min(blur.height() - 1));
        let light = if night {
            0.025 + 0.16 * edge.powi(14) - 0.012 * dy / radius
        } else if layer == Layer::Queue {
            0.82 + 0.13 * edge.powi(12) - 0.024 * dy / radius
        } else {
            0.71 + 0.22 * edge.powi(14) - 0.10 * dy / radius
        };
        for c in 0..3 {
            pix[c] = (sample[c] as f32 * (if night { 0.54 } else { 1. - light }) + light * 251.)
                .clamp(0., 255.) as u8
        }
    }
    let out = Image::from_rgb8(SharedPixelBuffer::clone_from_slice(crop.as_raw(), w, h));
    if layer == Layer::Queue {
        u.set_queue_glass(out)
    } else if popup {
        u.set_frosted(out)
    } else {
        u.set_glass(out)
    }
}
