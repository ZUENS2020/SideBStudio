//! A small moving field of colour. The album stays fixed; the palette moves.
use slint::{Image, Rgb8Pixel, SharedPixelBuffer};

type Color = [f32; 3];
type Palette = [Color; 6];
const GREY: Palette = [
    [70., 70., 72.],
    [72., 72., 74.],
    [55., 55., 58.],
    [57., 57., 60.],
    [48., 48., 51.],
    [38., 38., 40.],
];
fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
fn dist(a: Color, b: Color) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}
fn luma(c: Color) -> f32 {
    0.27 * c[0] + 0.58 * c[1] + 0.15 * c[2]
}
fn sample(pic: &Image) -> Palette {
    let Some(p) = pic.to_rgb8() else { return GREY };
    let mut bins = [[0f32; 4]; 512];
    for rgb in p.as_slice().iter().step_by(3) {
        let i = (rgb.r >> 5) as usize * 64 + (rgb.g >> 5) as usize * 8 + (rgb.b >> 5) as usize;
        let b = &mut bins[i];
        b[0] += rgb.r as f32;
        b[1] += rgb.g as f32;
        b[2] += rgb.b as f32;
        b[3] += 1.;
    }
    let mut picked: Palette = [[0.; 3]; 6];
    for n in 0..6 {
        let mut best = -1.;
        let mut color = [0.; 3];
        for &[r, g, b, w] in &bins {
            if w < 2. {
                continue;
            }
            let c = [r / w, g / w, b / w];
            let y = luma(c);
            let sat = dist(c, [y; 3]).sqrt();
            let different = picked[..n]
                .iter()
                .map(|&o| dist(c, o))
                .fold(65000., f32::min)
                .sqrt();
            // Preserve small, contrasting regions of an otherwise monochrome cover.
            let score = w.powf(0.27) * (0.36 + (sat / 105.).min(1.15)) * different;
            if score > best {
                best = score;
                color = c
            }
        }
        picked[n] = color;
    }
    picked.sort_by(|a, b| luma(*b).total_cmp(&luma(*a)));
    let tones = picked.map(|c| {
        let y = luma(c);
        let contrast = 0.68 + 0.36 * (1. - y / 255.);
        let brightness = 22. + y * 0.425;
        c.map(|a| (brightness + (a - y) * contrast * 0.56).clamp(14., 184.))
    });
    [
        mix(tones[0], tones[1], 0.4),
        tones[2],
        tones[3],
        tones[1],
        tones[5],
        mix(tones[4], [19., 19., 22.], 0.63),
    ]
}

pub struct Field {
    from: Palette,
    to: Palette,
    fade: f32,
    phase: f32,
    envelope: f32,
}
impl Default for Field {
    fn default() -> Self {
        Self {
            from: GREY,
            to: GREY,
            fade: 1.,
            phase: 1.,
            envelope: 0.,
        }
    }
}
impl Field {
    fn colors(&self) -> Palette {
        let v = self.fade * self.fade * (3. - 2. * self.fade);
        std::array::from_fn(|i| mix(self.from[i], self.to[i], v))
    }
    pub fn change(&mut self, pic: &Image, snap: bool) {
        let palette = sample(pic);
        self.from = self.colors();
        self.to = palette;
        self.fade = if snap || self.from == self.to { 1. } else { 0. };
    }
    pub fn moving(&self) -> bool {
        self.fade < 1.
    }
    pub fn render(&mut self, dt: f32, rms: f32, playing: bool) -> Image {
        self.fade = (self.fade + dt * 1.25).min(1.);
        let power = (rms * 3.8).clamp(0., 1.);
        self.envelope += (power - self.envelope)
            * (1. - (-dt * if power > self.envelope { 5. } else { 2. }).exp());
        if playing {
            self.phase += dt * (0.37 + self.envelope * 0.23);
        }
        let p = self.phase;
        let colors = self.colors();
        let points = [
            (
                0.27 + 0.26 * (p * 0.74).sin(),
                0.18 + 0.19 * (p * 0.79).cos(),
                6.5,
            ),
            (
                0.70 + 0.28 * (p * 0.83).cos(),
                0.38 + 0.30 * (p * 0.92).sin(),
                7.,
            ),
            (
                0.48 + 0.39 * (p * 0.68 + 2.).sin(),
                0.50 + 0.33 * (p * 0.47 + 1.).cos(),
                8.,
            ),
            (0.68 + 0.31 * p.sin(), 0.86 + 0.21 * p.cos(), 6.),
            (0.14 + 0.14 * p.cos(), 0.74 + 0.20 * (p * 1.1).sin(), 5.),
            (
                0.56 + 0.37 * (p * 0.62).cos(),
                0.48 + 0.4 * (p * 0.58).cos(),
                4.,
            ),
        ];
        const W: u32 = 96;
        const H: u32 = 64;
        let mut tiny = image::RgbImage::new(W, H);
        for (i, j, px) in tiny.enumerate_pixels_mut() {
            let u = i as f32 / W as f32;
            let v = j as f32 / H as f32;
            let x = u + 0.092 * (v * 5.2 + p * 0.69).sin();
            let y = v + 0.095 * (u * 4.1 + p * 0.83).cos();
            let mut c = [0.; 3];
            let mut sum = 0.;
            for ((a, b, k), color) in points.iter().zip(colors) {
                let f = 1. / (1. + k * ((a - x) * (a - x) * 1.6 + (b - y) * (b - y))).powi(3);
                sum += f;
                for t in 0..3 {
                    c[t] += f * color[t]
                }
            }
            let gain =
                (1.01 - 0.29 * v * v - 0.17 * (u - 0.5).powi(2) + self.envelope * 0.07) / sum;
            px.0 = c.map(|value| (value * gain + 2.).round() as u8);
        }
        // Interpolate before giving the texture to Slint's nearest-neighbour software backend.
        let rgb = image::imageops::resize(&tiny, 480, 320, image::imageops::FilterType::Triangle);
        Image::from_rgb8(SharedPixelBuffer::<Rgb8Pixel>::clone_from_slice(
            rgb.as_raw(),
            480,
            320,
        ))
    }
}
