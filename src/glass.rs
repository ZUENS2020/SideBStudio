use crate::Studio;
use image::{RgbImage, imageops};
use slint::{Image, SharedPixelBuffer};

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
