//! Side B's album field. Rasterize the small control grid directly into a
//! GPU surface, then let the normal image path apply its Mitchell filter.
use i_slint_core::graphics::{Image, Rgb8Pixel, Rgba8Pixel, SharedPixelBuffer};
use skia_safe::{AlphaType, ColorType, Data, FilterMode, ImageInfo, RuntimeEffect, Shader};
use std::cell::{Cell, RefCell};

type Pixels = SharedPixelBuffer<Rgba8Pixel>;
#[derive(Clone)]
pub struct Album {
    art: Shader,
    colors: [[f32; 4]; 6],
}
enum Source {
    Animated(Frame),
    Sampled(skia_safe::Image),
}
struct Frame {
    album: Album,
    motion: [f32; 4],
    fraction: f32,
    cpu: Box<dyn Fn() -> Pixels>,
}

thread_local! {
    #[cfg(windows)]
    static RETURNING: Cell<bool> = const { Cell::new(false) };
    static RELEASE_LAYERS: Cell<bool> = const { Cell::new(false) };
    static OUTPUT: Option<RuntimeEffect> = RuntimeEffect::make_for_shader(include_str!("flow-output.sksl"),None).ok();
    static NOISE: Option<Shader> = noise_shader();
    static FRAME: RefCell<Option<(Image,Source)>> = const {RefCell::new(None)};
    static FAILED: Cell<bool> = const {Cell::new(false)};
    static EFFECT: Result<RuntimeEffect,String> = RuntimeEffect::make_for_shader(include_str!("flow.sksl"),None);
    #[cfg(feature = "flow-validation")]
    static CHECK: Cell<bool> = Cell::new(std::env::var_os("SIDEB_VERIFY_FLOW").is_some());
}

#[cfg(windows)]
pub fn returning() {
    RETURNING.set(true);
}
#[cfg(windows)]
pub(crate) fn take_return() -> bool {
    RETURNING.replace(false)
}

// Hidden layers stop receiving visit_layer callbacks after navigation.
pub fn retire_layers() {
    RELEASE_LAYERS.set(true);
}
pub(crate) fn pending_retirement() -> bool {
    RELEASE_LAYERS.get()
}
pub(crate) fn take_retirement() -> bool {
    RELEASE_LAYERS.replace(false)
}

pub fn available() -> bool {
    crate::liquid::available()
        && !FAILED.get()
        && EFFECT.with(|e| {
            if let Err(error) = e {
                eprintln!("Flow shader: {error}");
                FAILED.set(true);
            }
            e.is_ok()
        })
}

pub fn clear() {
    FRAME.with_borrow_mut(|slot| *slot = None);
}

impl Album {
    pub fn new(colors: [[f32; 3]; 6], pixels: &[[f32; 3]; 144]) -> Option<Self> {
        let album = Self::prepare(colors, pixels);
        if album.is_none() {
            FAILED.set(true);
        }
        album
    }
    fn prepare(colors: [[f32; 3]; 6], pixels: &[[f32; 3]; 144]) -> Option<Self> {
        let rgba = pixels.map(|[r, g, b]| [r / 255., g / 255., b / 255., 1.]);
        let info = ImageInfo::new((12, 12), ColorType::RGBAF32, AlphaType::Opaque, None);
        let image = skia_safe::images::raster_from_data(
            &info,
            Data::new_copy(bytemuck::cast_slice(&rgba)),
            12 * 16,
        )?;
        let art = image.to_raw_shader(None, FilterMode::Linear, None)?;
        Some(Self {
            art,
            colors: colors.map(|[r, g, b]| [r, g, b, 1.]),
        })
    }
    // The transient image is an identity token for a single window's latest
    // frame. It carries no screen-sized buffer and never enters the file cache.
    pub fn frame(
        &self,
        motion: [f32; 4],
        fraction: f32,
        cpu: impl Fn() -> Pixels + 'static,
    ) -> Image {
        publish(Source::Animated(Frame {
            album: self.clone(),
            motion,
            fraction,
            cpu: Box::new(cpu),
        }))
    }
}
impl Frame {
    fn render(&self, canvas: &skia_safe::Canvas) -> Option<skia_safe::Image> {
        canvas.recording_context()?;
        let mut params = [[0f32; 4]; 8];
        params[0] = self.motion;
        params[1][0] = self.fraction;
        params[2..].copy_from_slice(&self.album.colors);
        let shader = EFFECT.with(|effect| {
            effect.as_ref().ok()?.make_shader(
                Data::new_copy(bytemuck::cast_slice(&params)),
                &[self.album.art.clone().into()],
                None,
            )
        })?;
        let info = crate::image_info((128, 80), ColorType::RGBAF16, AlphaType::Opaque);
        let mut target = canvas.new_surface(&info, None)?;
        let mut paint = skia_safe::Paint::default();
        paint
            .set_shader(shader)
            .set_blend_mode(skia_safe::BlendMode::Src);
        target.canvas().draw_paint(&paint);
        #[cfg(feature = "flow-validation")]
        if CHECK.get() {
            let info = crate::image_info((128, 80), ColorType::RGBA8888, AlphaType::Opaque);
            let cpu = (self.cpu)();
            let mut bytes = vec![0u8; 128 * 80 * 4];
            if !target.read_pixels(&info, &mut bytes, 128 * 4, (0, 0)) {
                return None;
            }
            let mut max = 0;
            let mut sum = 0u32;
            for (a, b) in bytes.iter().zip(cpu.as_bytes()) {
                let diff = a.abs_diff(*b);
                max = max.max(diff);
                sum += diff as u32;
            }
            eprintln!("Flow comparison max={max} sum={sum}");
        }
        Some(target.image_snapshot())
    }
}

fn publish(source: Source) -> Image {
    let token = Image::from_rgb8(SharedPixelBuffer::<Rgb8Pixel>::new(1, 1));
    FRAME.with_borrow_mut(|slot| *slot = Some((token.clone(), source)));
    token
}

/// Crossfades and still frames already have fixed-point CPU samples.
/// Keep their fractional bits until the same final pass used for motion.
pub fn sampled(rgb: impl Iterator<Item = [f32; 3]>) -> Option<Image> {
    let rgba: Vec<_> = rgb.map(|[r, g, b]| [r, g, b, 1.0]).collect();
    let info = crate::image_info((128, 80), ColorType::RGBAF32, AlphaType::Opaque);
    let grid = skia_safe::images::raster_from_data(
        &info,
        Data::new_copy(bytemuck::cast_slice(&rgba)),
        128 * 16,
    )?;
    Some(publish(Source::Sampled(grid)))
}

pub(crate) fn resolve(image: &Image, canvas: &skia_safe::Canvas) -> Option<skia_safe::Image> {
    FRAME.with_borrow(|slot| {
        let (_, source) = slot.as_ref().filter(|(token, _)| token == image)?;
        match source {
            Source::Sampled(grid) => Some(grid.clone()),
            Source::Animated(frame) => frame.render(canvas).or_else(|| {
                FAILED.set(true);
                super::cached_image::image_buffer_to_skia_image(
                    &i_slint_core::graphics::SharedImageBuffer::RGBA8((frame.cpu)()),
                )
            }),
        }
    })
}

fn noise_shader() -> Option<Shader> {
    // Periodic void-and-cluster ranking, 64x64, 16 samples per threshold.
    let bytes: &[u8; 4096] = include_bytes!("flow-noise.bin");
    let info = ImageInfo::new((64, 64), ColorType::Alpha8, AlphaType::Premul, None);
    let noise = skia_safe::images::raster_from_data(&info, Data::new_copy(bytes), 64)?;
    let repeat = skia_safe::TileMode::Repeat;
    noise.to_shader((repeat, repeat), FilterMode::Nearest, None)
}

pub(crate) fn output(
    token: &Image,
    grid: &skia_safe::Image,
    sampling: skia_safe::SamplingOptions,
    scale: [f32; 2],
) -> Option<Shader> {
    if !FRAME.with_borrow(|slot| slot.as_ref().is_some_and(|(image, _)| image == token)) {
        return None;
    }
    let grid = grid.to_shader(None, sampling, None)?;
    let noise = NOISE.with(Clone::clone)?;
    OUTPUT.with(|effect| {
        effect.as_ref()?.make_shader(
            Data::new_copy(bytemuck::bytes_of(&scale)),
            &[grid.into(), noise.into()],
            None,
        )
    })
}
