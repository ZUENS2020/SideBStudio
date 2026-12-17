//! Live, low-frequency diffusion of the current artwork. Pre-filter once per
//! album, then advect its colours through a smooth, moving coordinate field.
use i_slint_renderer_skia::flow;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::rc::Rc;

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
    let Some(p) = pic.to_rgba8() else { return GREY };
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
        let contrast = 0.90 + 0.30 * (1. - y / 255.);
        let brightness = 19. + y * 0.47;
        c.map(|a| (brightness + (a - y) * contrast * 0.91).clamp(7., 225.))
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

const GRID: usize = 12;
#[derive(Clone)]
struct Wash {
    palette: Palette,
    blurred: [Color; GRID * GRID],
}
impl Wash {
    fn empty() -> Self {
        Self {
            palette: [
                [145., 68., 100.],
                [81., 64., 139.],
                [62., 97., 135.],
                [106., 57., 93.],
                [55., 38., 68.],
                [18., 18., 33.],
            ],
            blurred: [[54., 45., 74.]; GRID * GRID],
        }
    }
    fn from_album(pic: &Image) -> Self {
        let Some(rgb) = pic.to_rgba8().filter(|p| p.width() > 0 && p.height() > 0) else {
            return Self::empty();
        };
        let Some(art) = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(
            rgb.width(),
            rgb.height(),
            rgb.as_bytes(),
        ) else {
            return Self::empty();
        };
        let thumb = image::imageops::thumbnail(&art, GRID as u32, GRID as u32);
        let tiny = image::RgbImage::from_fn(GRID as u32, GRID as u32, |x, y| {
            let [r, g, b, _] = thumb[(x, y)].0;
            image::Rgb([r, g, b])
        });
        let filtered = image::imageops::blur(&tiny, 1.18);
        let mut blurred = [[0.; 3]; GRID * GRID];
        let mean =
            filtered.as_raw().iter().map(|x| *x as f32).sum::<f32>() / (GRID * GRID * 3) as f32;
        for (out, pixel) in blurred.iter_mut().zip(filtered.pixels()) {
            let c = pixel.0.map(|v| v as f32);
            let y = luma(c);
            *out = c.map(|v| (74. + (y - mean) * 0.92 + (v - y) * 1.35).clamp(6., 217.))
        }
        Self {
            palette: sample(pic),
            blurred,
        }
    }
    fn blend(&self, other: &Self, t: f32) -> Self {
        let palette = std::array::from_fn(|i| mix(self.palette[i], other.palette[i], t));
        let blurred = std::array::from_fn(|i| mix(self.blurred[i], other.blurred[i], t));
        Self { palette, blurred }
    }
    fn lookup(&self, u: f32, v: f32) -> Color {
        // Reflect around the edges, never wrap a seam through the frame.
        let point = |v: f32| (1. - (v - 1.).abs().min(1.)) * (GRID - 1) as f32;
        let x = point(u);
        let y = point(v);
        let i = (x as usize).min(GRID - 2);
        let j = (y as usize).min(GRID - 2);
        let k = j * GRID + i;
        let a = x - i as f32;
        let row = |n: usize| mix(self.blurred[n], self.blurred[n + 1], a);
        mix(row(k), row(k + GRID), y - j as f32)
    }
}
const W: usize = 128;
const H: usize = 80;
const CHANNELS: usize = W * H * 3;

// Keep the slowly varying colour field in fixed point. Only its nonlinear
// control samples need all six folds and palette lookups. Every display
// frame still has its own fractional position, even on a 240 Hz panel.
#[derive(Default)]
struct Span {
    left: Vec<u16>,
    right: Vec<u16>,
    elapsed: f32,
    length: f32,
}
impl Span {
    fn pixels(&self, dst: &mut [Rgba8Pixel]) {
        let b = (self.elapsed / self.length * 256.).round().clamp(0., 256.) as u32;
        let a = 256 - b;
        // Write Skia's native upload layout directly. Keep the control
        // samples RGB and insert opaque alpha only at the output.
        let mix = |x: u16, y: u16| ((a * u32::from(x) + b * u32::from(y) + 32768) >> 16) as u8;
        let left = self.left.as_chunks::<3>().0;
        let right = self.right.as_chunks::<3>().0;
        for ((out, x), y) in dst.iter_mut().zip(left).zip(right) {
            *out = [mix(x[0], y[0]), mix(x[1], y[1]), mix(x[2], y[2]), 255].into();
        }
    }
}

pub struct Field {
    span: Span,
    from: Wash,
    to: Rc<Wash>,
    gpu: Option<flow::Album>,
    motion: [f32; 4],
    fade: f32,
    phase: f32,
    envelope: f32,
    speed: f32,
    pub rate: f32,
}
impl Default for Field {
    fn default() -> Self {
        Self {
            span: Span::default(),
            from: Wash::empty(),
            to: Rc::new(Wash::empty()),
            gpu: None,
            motion: [0.; 4],
            fade: 1.,
            phase: 1.4,
            envelope: 0.,
            speed: 0.,
            rate: 1.,
        }
    }
}
impl Field {
    fn colors(&self) -> Wash {
        if self.fade >= 1. {
            return (*self.to).clone();
        }
        let t = self.fade * self.fade * (3. - 2. * self.fade);
        self.from.blend(&self.to, t)
    }
    pub fn change(&mut self, pic: &Image, snap: bool) {
        self.span.length = 0.;
        self.from = self.colors();
        self.to = Rc::new(Wash::from_album(pic));
        self.gpu = None;
        self.fade = if snap { 1. } else { 0. };
    }
    pub fn moving(&self) -> bool {
        self.fade < 1. || self.speed > 0.001
    }
    fn advance(&mut self, dt: f32, rms: f32, playing: bool, still: bool) {
        if still {
            self.fade = 1.;
            self.speed = 0.;
            self.envelope = 0.;
            return;
        }
        self.fade = (self.fade + dt * 0.87).min(1.);
        let power = if playing {
            (rms * 3.8).clamp(0., 1.)
        } else {
            0.
        };
        self.envelope += (power - self.envelope)
            * (1. - (-dt * if power > self.envelope { 4.3 } else { 2.6 }).exp());
        self.speed = (self.speed + if playing { dt * 2.8 } else { -dt * 1.32 }).clamp(0., 1.);
        self.phase += dt * self.rate * self.speed * (0.45 + self.envelope * 0.14);
        // All phase multipliers have at most two decimal places. Wrap on a
        // shared period to retain sub-frame precision over long sessions.
        let cycle = std::f32::consts::TAU * 100.;
        if self.phase >= cycle {
            self.phase -= cycle;
        }
    }
    pub fn render(&mut self, dt: f32, rms: f32, playing: bool, still: bool) -> Image {
        self.render_with(
            dt,
            rms,
            playing,
            still,
            !cfg!(feature = "view-tests") && flow::available(),
        )
    }
    fn render_with(&mut self, dt: f32, rms: f32, playing: bool, still: bool, gpu: bool) -> Image {
        self.advance(dt, rms, playing, still);
        let mut span = std::mem::take(&mut self.span);
        let stride = (1. / 24.) / self.rate.max(1.);
        let immediate = !self.moving() && !playing || still || dt <= 0.;
        // Keep the CPU reference for album crossfades, software, motion
        // probes and still frames. Stable albums upload the 12x12 grid once.
        let accelerated = !immediate && self.fade >= 1. && gpu;
        if accelerated != self.gpu.is_some() {
            span.length = 0.;
            self.gpu = if accelerated {
                flow::Album::new(self.to.palette, &self.to.blurred)
            } else {
                None
            };
        }
        span.elapsed += dt;
        let reset = immediate || span.length != stride || span.elapsed >= stride * 2.;
        if reset || span.elapsed >= stride {
            if reset {
                span.elapsed = 0.;
                span.length = stride;
                if self.gpu.is_some() {
                    self.motion[..2].copy_from_slice(&[self.phase, self.envelope]);
                    span.left = Vec::new();
                    span.right = Vec::new();
                } else {
                    span.left.resize(CHANNELS, 0);
                    span.right.resize(CHANNELS, 0);
                    self.sample(&mut span.left);
                }
            } else {
                span.elapsed -= stride;
                std::mem::swap(&mut span.left, &mut span.right);
                self.motion.copy_within(2..4, 0);
            }
            if !immediate {
                // Project just the next control point and restore the exact
                // audio-clock state. This adds no frame of playback latency.
                let state = (self.fade, self.phase, self.envelope, self.speed);
                self.advance(stride - span.elapsed, rms, playing, still);
                if self.gpu.is_some() {
                    self.motion[2..].copy_from_slice(&[self.phase, self.envelope]);
                } else {
                    self.sample(&mut span.right);
                }
                (self.fade, self.phase, self.envelope, self.speed) = state;
            }
        }
        if let Some(album) = &self.gpu {
            let wash = self.to.clone();
            let motion = self.motion;
            let fraction = (span.elapsed / span.length * 256.).round().clamp(0., 256.) / 256.;
            self.span = span;
            return album.frame(motion, fraction, move || {
                let mut exact = Span {
                    left: vec![0; CHANNELS],
                    right: vec![0; CHANNELS],
                    elapsed: fraction,
                    length: 1.,
                };
                Self::evaluate(&wash, motion[0], motion[1], &mut exact.left);
                Self::evaluate(&wash, motion[2], motion[3], &mut exact.right);
                let mut pixels = SharedPixelBuffer::new(W as u32, H as u32);
                exact.pixels(pixels.make_mut_slice());
                pixels
            });
        }
        if gpu {
            let t = (span.elapsed / span.length).clamp(0., 1.);
            let left = span.left.as_chunks::<3>().0;
            let right = span.right.as_chunks::<3>().0;
            let samples = left.iter().zip(right).map(|(a, b)| {
                std::array::from_fn(|i| {
                    let x = f32::from(a[i]);
                    (x + (f32::from(b[i]) - x) * t) / (256. * 255.)
                })
            });
            if let Some(image) = flow::sampled(samples) {
                if immediate {
                    span.length = 0.;
                }
                self.span = span;
                return image;
            }
        }
        let mut pixels = SharedPixelBuffer::<Rgba8Pixel>::new(W as u32, H as u32);
        span.pixels(pixels.make_mut_slice());
        if immediate {
            span.length = 0.;
        }
        self.span = span;
        #[cfg(all(windows, feature = "view-tests"))]
        if playing {
            crate::validation::pixel(&mut pixels);
        }
        Image::from_rgba8(pixels)
    }
    fn sample(&self, dst: &mut [u16]) {
        Self::evaluate(&self.colors(), self.phase, self.envelope, dst)
    }
    fn evaluate(wash: &Wash, p: f32, envelope: f32, dst: &mut [u16]) {
        let points = [
            (
                0.22 + 0.29 * (p * 0.83).sin(),
                0.14 + 0.24 * (p * 0.71).cos(),
                8.1,
            ),
            (
                0.76 + 0.25 * (p * 0.69).cos(),
                0.31 + 0.29 * (p * 0.82).sin(),
                9.6,
            ),
            (
                0.46 + 0.40 * (p * 0.58 + 1.92).sin(),
                0.40 + 0.25 * (p * 0.57).cos(),
                11.4,
            ),
            (0.69 + 0.31 * (p * 0.86).sin(), 0.81 + 0.20 * p.cos(), 8.9),
            (0.10 + 0.15 * p.cos(), 0.68 + 0.24 * (p * 1.1).sin(), 7.5),
            (
                0.54 + 0.36 * (p * 0.65).cos(),
                0.52 + 0.41 * (p * 0.58).cos(),
                7.4,
            ),
        ];
        // Wide moving folds under an independent, slowly revolving copy of
        // the pre-blurred artwork. Cubic reconstruction at panel resolution.
        let (sin, cos) = (0.36 * p).sin_cos();
        let amp = 0.118 + envelope * 0.026;
        let tx = 1. + 0.17 * (0.4 * p).sin();
        let ty = 1. + 0.18 * (0.39 * p).cos();
        for (n, px) in dst.as_chunks_mut::<3>().0.iter_mut().enumerate() {
            let u = (n % W) as f32 / (W - 1) as f32;
            let v = (n / W) as f32 / (H - 1) as f32;
            let a = u + amp * (5.6 * v + p * 0.87 + u * 2.3).sin();
            let b = v + amp * (5.3 * a - p * 1.08 - v * 2.6).cos();
            let x = a + 0.060 * (8.1 * b - p * 0.87).sin();
            let y = b + 0.059 * (7.9 * x + p * 1.04).sin();
            let mut c = [0.; 3];
            let mut sum = 0.;
            for (&(ax, ay, k), color) in points.iter().zip(wash.palette) {
                let r = 1. + k * ((x - ax).powi(2) * 1.34 + (y - ay).powi(2));
                let f = 1. / (r * r * r);
                sum += f;
                for i in 0..3 {
                    c[i] += f * color[i]
                }
            }
            let blurred = wash.lookup(
                tx + 0.76 * ((x - 0.5) * cos - (y - 0.5) * sin),
                ty + 0.76 * ((y - 0.5) * cos + (x - 0.5) * sin),
            );
            let color = mix(c.map(|val| val / sum), blurred, 0.31);
            // A second slow fold carries light across near-monochrome artwork,
            // independent of the brighter pools. Soft roll-off keeps text legible.
            let wave = (4.1 * y + 3.4 * x - p * 0.74).sin() * (3.5 * x - 2.8 * y + p * 0.61).cos();
            let shade = 1.04 - 0.30 * v * v - 0.115 * u + 0.065 * envelope + 0.245 * wave;
            let energy = luma(color).max(1.) * shade;
            let soft = if energy > 85. {
                85. + 26. * (1. - 26. / (energy - 59.))
            } else {
                energy
            };
            let gain = shade * soft / energy;
            for (dest, c) in px.iter_mut().zip(color) {
                *dest = ((c * gain + 2.).clamp(0., 255.) * 256.) as u16;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_handoff_keeps_phase_and_restores_cpu_buffers() {
        use std::time::{Duration, Instant};
        let mut cpu = Field::default();
        let mut accelerated = Field::default();
        let mut costs = [Duration::ZERO; 2];
        for i in 0..360 {
            let live = i > 0 && i < 340;
            let level = (i % 31) as f32 / 90.;
            for (index, field) in [&mut cpu, &mut accelerated].into_iter().enumerate() {
                let start = Instant::now();
                let frame = field.render_with(1. / 120., level, true, false, live && index == 1);
                if live {
                    costs[index] += start.elapsed();
                }
                if index == 1 && live {
                    assert_eq!(frame.size().width, 1);
                    assert!(field.span.left.is_empty() && field.span.right.is_empty());
                } else {
                    assert_eq!(frame.size().width, W as u32);
                }
            }
            assert_eq!(
                (cpu.phase, cpu.speed, cpu.envelope),
                (accelerated.phase, accelerated.speed, accelerated.envelope)
            );
        }
        flow::clear();
        eprintln!("CPU field preparation (excludes Skia draw): {costs:?}");
    }
    #[test]
    fn upload_matches_rgb_at_every_fractional_step() {
        let mut span = Span {
            left: vec![0, 255 << 8, 127, 128, 129, 42977],
            right: vec![255 << 8, 0, 128, 129, 127, 111],
            length: 256.,
            elapsed: 0.,
        };
        for b in 0..=256u32 {
            span.elapsed = b as f32;
            let mut output = [Rgba8Pixel::default(); 2];
            span.pixels(&mut output);
            for (i, px) in output.iter().enumerate() {
                let rgb = std::array::from_fn(|j| {
                    let n = i * 3 + j;
                    (((256 - b) * u32::from(span.left[n]) + b * u32::from(span.right[n]) + 32768)
                        >> 16) as u8
                });
                assert_eq!([px.r, px.g, px.b], rgb);
                assert_eq!(px.a, 255);
            }
        }
    }

    #[test]
    fn interpolation_is_continuous_at_refresh_rate_and_really_stops() {
        let mut field = Field::default();
        let mut last = Vec::new();
        let mut max_mean = 0f32;
        for i in 0..300 {
            let dt = if i == 96 { 0.118 } else { 0.005 };
            if i == 145 {
                field.rate = 1.72;
            }
            if i == 232 {
                field.rate = 0.52;
            }
            let img = field
                .render(dt, if i < 111 { 0.08 } else { 0.16 }, true, false)
                .to_rgba8()
                .unwrap();
            let bytes = img.as_bytes();
            if i > 60 && i != 145 && i != 232 {
                assert_ne!(bytes, last.as_slice(), "repeated sample at {i}");
            }
            last = bytes.to_vec();
            let mut reference = vec![0; CHANNELS];
            field.sample(&mut reference);
            let error = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|px| &px[..3])
                .zip(reference)
                .map(|(&v, r)| f32::from(v.abs_diff(((u32::from(r) + 128) >> 8) as u8)))
                .sum::<f32>()
                / CHANNELS as f32;
            max_mean = max_mean.max(error);
        }
        assert!(max_mean < 0.70, "mean reconstruction error {max_mean}");
        let frozen = field.render(0.005, 0., false, true).to_rgba8().unwrap();
        for _ in 0..3 {
            assert_eq!(
                frozen.as_bytes(),
                field
                    .render(0.020, 0.25, true, true)
                    .to_rgba8()
                    .unwrap()
                    .as_bytes()
            );
        }
    }
    #[test]
    fn flat_cover_retains_motion_and_reduced_motion_is_stable() {
        let album = Image::from_rgb8(SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(
            &[128u8; 48 * 48 * 3],
            48,
            48,
        ));
        let mut f = Field::default();
        f.change(&album, true);
        let left = f.render(0., 0., true, false).to_rgba8().unwrap();
        for _ in 0..500 {
            f.advance(0.005, 0., true, false)
        }
        let right = f.render(0., 0., true, false).to_rgba8().unwrap();
        let sum = left
            .as_bytes()
            .iter()
            .zip(right.as_bytes())
            .map(|(a, b)| a.abs_diff(*b) as usize)
            .sum::<usize>();
        assert!(sum > 3 * CHANNELS);
        let still = f.render(0.1, 0., false, true).to_rgba8().unwrap();
        assert_eq!(
            still.as_bytes(),
            f.render(1., 1., true, true).to_rgba8().unwrap().as_bytes()
        );
    }
    #[test]
    fn playback_flows_and_pause_settles() {
        let mut f = Field::default();
        let before = f.render(0., 0., false, false).to_rgba8().unwrap();
        for _ in 0..180 {
            f.advance(1. / 60., 0.07, true, false);
        }
        let now = f.render(0., 0., true, false).to_rgba8().unwrap();
        let delta = before
            .as_bytes()
            .iter()
            .zip(now.as_bytes())
            .map(|(a, b)| a.abs_diff(*b) as usize)
            .sum::<usize>();
        assert!(delta > CHANNELS * 6);
        for _ in 0..120 {
            f.advance(1. / 60., 0., false, false)
        }
        assert!(!f.moving());
        let phase = f.phase;
        f.advance(1., 0.3, false, false);
        f.advance(1., 0.3, true, true);
        assert_eq!(f.phase, phase);
    }
}
