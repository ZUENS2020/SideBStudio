use image::{RgbImage, Rgba, RgbaImage};
pub const SIZE: u32 = 540;
// Invert the projective transform of the rigid front plane, using the
// same camera for the six transparent faces. Only the front holds art.
pub fn render(art: Option<&RgbImage>, dx: f32, dy: f32) -> RgbaImage {
    let (sy, cy) = (0.67 * (dx * 1.45).tanh()).sin_cos();
    let (sx, cx) = (0.43 * (dy * 1.55).tanh()).sin_cos();
    let (u, v, n) = (
        [cy, 0., sy],
        [-sy * sx, cx, cy * sx],
        [-sy * cx, -sx, cy * cx],
    );
    let mut out = RgbaImage::new(SIZE, SIZE);
    for (x, y, pix) in out.enumerate_pixels_mut() {
        let (a, b) = (x as f32 - 270., y as f32 - 270.);
        let ray = |m: [f32; 3]| m[0] * a + m[1] * b + m[2] * 855.;
        let rz = ray(n);
        let z = 855. * n[2] / rz;
        let (s, t) = (
            z * ray(u) - 855. * u[2] + 229.,
            z * ray(v) - 855. * v[2] + 203.,
        );
        if s < 0. || t < 0. || s >= 458. || t >= 406. {
            continue;
        }
        let d = s.min(458. - s).min(t).min(406. - t);
        let mut c = if (54.0..454.).contains(&s) && (3.0..403.).contains(&t) {
            if let Some(im) = art {
                im.get_pixel(
                    ((s - 54.) * im.width() as f32 / 400.) as u32,
                    ((t - 3.) * im.height() as f32 / 400.) as u32,
                )
                .0
            } else {
                let r = (s - 254.).hypot(t - 203.);
                if r > 168. || r < 24. {
                    [251, 78, 119]
                } else if r < 61. {
                    [255, 241, 189]
                } else if r % 6. < 1. {
                    [79, 64, 95]
                } else {
                    [28, 23, 43]
                }
            }
        } else if d < 1.8 || (s - 52.).abs() < 1. {
            [136, 131, 110]
        } else if s < 53. && ((s + 4. * t) % 9. < 1.2) {
            [203, 197, 164]
        } else {
            [246, 244, 216]
        };
        let shine = (1. - ((s + 0.52 * t - 375. - sy * 500.) / 53.).abs())
            .max(0.)
            .powi(3)
            * 0.24;
        for ch in &mut c {
            *ch = (*ch as f32 * (1. - shine) + 255. * shine) as u8
        }
        *pix = Rgba([c[0], c[1], c[2], if s < 51. && d > 2. { 142 } else { 255 }])
    }
    let point = |s: f32, t: f32, h: f32| {
        let q = |i: usize| u[i] * (s - 229.) + v[i] * (t - 203.) + n[i] * h;
        let k = 855. / (855. + q(2));
        (270. + k * q(0), 270. + k * q(1))
    };
    let mut line = |a: (f32, f32), b: (f32, f32), col: Rgba<u8>, back: bool| {
        let steps = (a.0 - b.0).abs().max((a.1 - b.1).abs()).ceil() as u32;
        for i in 0..=steps {
            let f = i as f32 / steps.max(1) as f32;
            let x = (a.0 + (b.0 - a.0) * f) as u32;
            let y = (a.1 + (b.1 - a.1) * f) as u32;
            if let Some(p) = out.get_pixel_mut_checked(x, y) {
                if !back || p[3] < 200 {
                    *p = col
                }
            }
        }
    };
    for z in [29., 26., 22., 4., 0.] {
        let col = if z == 4. || z == 26. {
            Rgba([255, 255, 244, 206])
        } else {
            Rgba([112, 106, 88, 175])
        };
        for k in [0., 2.5] {
            let pt = |x, y| point(x, y, z);
            for x in [k, 52. - k, 458. - k] {
                line(pt(x, k), pt(x, 406. - k), col, z > 0.);
                for y in [k, 406. - k] {
                    line(pt(x, y), point(x, y, 0.), col, true)
                }
            }
            for y in [k, 406. - k] {
                line(pt(k, y), pt(458. - k, y), col, z > 0.)
            }
        }
    }
    out
}
#[test]
fn front_center() {
    let a = RgbImage::from_pixel(8, 8, image::Rgb([10, 20, 30]));
    for k in [-1., 0., 1.] {
        let p = render(Some(&a), k, -k);
        assert_eq!(p[(270, 270)][3], 255);
        assert_eq!(p[(0, 0)][3], 0);
        assert!(p[(270, 270)][0] < 80)
    }
}
