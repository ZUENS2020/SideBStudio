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
        || u.get_page() == 4
        || u.get_drawer()
        || u.get_create()
        || u.get_panel()
    {
        return;
    }
    u.set_sampling(true);
    let shot = u.window().take_snapshot();
    u.set_sampling(false);
    let Ok(p) = shot else { return };
    let scale = u.window().scale_factor();
    let x = (u.get_lens_left() * scale).round() as u32;
    let y = (u.get_lens_top() * scale).round() as u32;
    let w = (u.get_lens_width() * scale).round() as u32;
    let h = (72. * scale).round() as u32;
    if w < h || h < 12 || x + w > p.width() || y + h > p.height() {
        return;
    }
    let mut crop = RgbImage::new(w, h);
    for (i, j, pix) in crop.enumerate_pixels_mut() {
        let k = ((y + j) * p.width() + x + i) as usize * 4;
        pix.0.copy_from_slice(&p.as_bytes()[k..k + 3]);
    }
    let blur = imageops::blur(&imageops::thumbnail(&crop, w / 4, h / 4), 2.6);
    let radius = h as f32 / 2.;
    for (i, j, pix) in crop.enumerate_pixels_mut() {
        let (a, b) = (i as f32, j as f32);
        let dx = a - a.clamp(radius, w as f32 - radius);
        let dy = b - radius;
        let edge = ((dx * dx + dy * dy).sqrt() / radius).min(1.);
        let bend = edge.powi(5) * 0.45;
        let sx = ((a - dx * bend) * 0.25) as u32;
        let sy = ((b - dy * bend) * 0.25) as u32;
        let sample = blur.get_pixel(sx.min(blur.width() - 1), sy.min(blur.height() - 1));
        let light = 0.71 + 0.22 * edge.powi(14) - 0.10 * dy / radius;
        for c in 0..3 {
            pix[c] = (sample[c] as f32 * (1. - light) + light * 251.).clamp(0., 255.) as u8
        }
    }
    u.set_glass(Image::from_rgb8(SharedPixelBuffer::clone_from_slice(
        crop.as_raw(),
        w,
        h,
    )));
}
