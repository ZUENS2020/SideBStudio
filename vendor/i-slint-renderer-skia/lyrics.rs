//! Render a cue from its fixed coverage masks. Only uniforms change while scrolling.
use i_slint_core::graphics::{Image, Rgb8Pixel, SharedPixelBuffer};
use skia_safe::{AlphaType, ColorType, Data, FilterMode, ImageInfo, RuntimeEffect, gpu};
use std::{cell::RefCell, sync::Arc};

pub struct Region {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}
pub trait Masks: Send + Sync {
    fn rgba(&self) -> Option<Region>;
    fn coverage(&self, style: Style) -> Vec<u8>;
}
#[derive(Clone, Copy, PartialEq)]
pub struct Style {
    pub width: usize,
    pub height: usize,
    pub start: usize,
    pub origin: usize,
    pub viewport: usize,
    pub opacity: f32,
    pub blur: f32,
}
struct Row {
    masks: Arc<dyn Masks>,
    style: Style,
    token: Image,
    texture: Option<skia_safe::Image>,
    sampler: Option<skia_safe::Shader>,
    cached: Option<skia_safe::Shader>,
    live: bool,
}
thread_local! {
    #[cfg(windows)]
    static UPLOADED: std::cell::Cell<usize> = const {std::cell::Cell::new(0)};
    static ROWS: RefCell<Vec<Row>> = const {RefCell::new(Vec::new())};
    static EFFECT: Option<RuntimeEffect> = RuntimeEffect::make_for_shader(include_str!("lyrics.sksl"),None).ok();
}
// ANGLE retains upload staging buffers even after the corresponding cues
// leave the viewport. Reclaim only after a batch and outside the scrolling frame.
#[cfg(windows)]
pub(crate) fn take_upload_batch() -> bool {
    UPLOADED.with(|bytes| {
        if bytes.get() < 2 * 1024 * 1024 {
            return false;
        }
        bytes.set(0);
        true
    })
}
pub fn begin() {
    ROWS.with_borrow_mut(|rows| rows.iter_mut().for_each(|r| r.live = false));
}
pub fn end() {
    ROWS.with_borrow_mut(|rows| rows.retain(|r| r.live));
}
pub fn clear() {
    ROWS.with_borrow_mut(|rows| rows.clear());
}
fn token() -> Image {
    Image::from_rgb8(SharedPixelBuffer::<Rgb8Pixel>::new(1, 1))
}
pub fn cue(masks: Arc<dyn Masks>, style: Style) -> Image {
    ROWS.with_borrow_mut(|rows| {
        if let Some(row) = rows.iter_mut().find(|r| Arc::ptr_eq(&masks, &r.masks)) {
            row.live = true;
            if row.style != style {
                row.cached = None;
                row.style = style;
                row.token = token();
            }
            return row.token.clone();
        }
        let token = token();
        rows.push(Row {
            masks,
            style,
            token: token.clone(),
            texture: None,
            sampler: None,
            cached: None,
            live: true,
        });
        token
    })
}
impl Row {
    fn draw(
        &mut self,
        canvas: &skia_safe::Canvas,
        width: f32,
        height: f32,
        alpha: f32,
    ) -> Option<()> {
        let s = self.style;
        let size = (s.width as i32, s.height as i32);
        if (width - s.width as f32).abs() < 0.01
            && (height - s.height as f32).abs() < 0.01
            && let Some(shader) = self.shader(canvas)
        {
            let mut paint = skia_safe::Paint::default();
            paint.set_shader(shader).set_alpha_f(alpha);
            #[cfg(feature = "flow-validation")]
            if std::env::var_os("SIDEB_VERIFY_MASKS").is_some() {
                let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
                let mut surface = canvas.new_surface(&info, None)?;
                let mut test = paint.clone();
                test.set_alpha_f(1.);
                surface.canvas().clear(skia_safe::Color::TRANSPARENT);
                surface
                    .canvas()
                    .draw_rect(skia_safe::Rect::from_wh(width, height), &test);
                let mut pixels = vec![0u8; s.width * s.height * 4];
                assert!(surface.read_pixels(&info, &mut pixels, s.width * 4, (0, 0)));
                let reference = self.masks.coverage(s);
                let diff = pixels
                    .chunks_exact(4)
                    .zip(&reference)
                    .map(|(rgba, a)| rgba.iter().map(|v| v.abs_diff(*a)).max().unwrap())
                    .max()
                    .unwrap_or(0);
                eprintln!("Mask pixels={} max={diff}", reference.len());
            }
            canvas.draw_rect(skia_safe::Rect::from_wh(width, height), &paint);
            return Some(());
        }
        let info = ImageInfo::new(size, ColorType::Alpha8, AlphaType::Premul, None);
        let data = Data::new_with_owner(self.masks.coverage(s));
        let image = skia_safe::images::raster_from_data(&info, data, s.width)?;
        let mut paint = skia_safe::Paint::default();
        paint.set_color(skia_safe::Color::WHITE).set_alpha_f(alpha);
        canvas.save();
        canvas.scale((width / s.width as f32, height / s.height as f32));
        canvas.draw_image_with_sampling_options(image, (0., 0.), FilterMode::Linear, Some(&paint));
        canvas.restore();
        Some(())
    }
    fn shader(&mut self, canvas: &skia_safe::Canvas) -> Option<skia_safe::Shader> {
        let mut ctx = canvas.direct_context()?;
        let s = self.style;
        if self
            .texture
            .as_ref()
            .is_none_or(|i| !i.is_valid(Some(ctx.as_recorder())))
        {
            self.cached = None;
            self.sampler = None;
            let Region {
                left,
                top,
                width,
                height,
                pixels: bytes,
            } = self.masks.rgba()?;
            let matrix = skia_safe::Matrix::translate((left as f32, top as f32));
            #[cfg(windows)]
            UPLOADED.with(|n| n.set(n.get() + bytes.len()));
            let info = ImageInfo::new(
                (width as i32, height as i32),
                ColorType::RGBA8888,
                AlphaType::Unpremul,
                None,
            );
            let src =
                skia_safe::images::raster_from_data(&info, Data::new_with_owner(bytes), width * 4)?;
            self.texture = Some(gpu::images::texture_from_image(
                &mut ctx,
                &src,
                gpu::Mipmapped::No,
                gpu::Budgeted::No,
            )?);
            let decal = skia_safe::TileMode::Decal;
            self.sampler =
                self.texture
                    .as_ref()?
                    .to_raw_shader((decal, decal), FilterMode::Nearest, &matrix);
        }
        if let Some(shader) = &self.cached {
            return Some(shader.clone());
        }
        let tex = self.sampler.clone()?;
        let params = [
            s.start as f32,
            s.origin as f32,
            s.viewport as f32,
            s.opacity,
            (s.blur.clamp(0., 2.) * 256.).floor(),
        ];
        self.cached = EFFECT.with(|fx| {
            fx.as_ref()?.make_shader(
                Data::new_copy(bytemuck::cast_slice(&params)),
                &[tex.into()],
                None,
            )
        });
        self.cached.clone()
    }
}
pub(crate) fn draw(
    token: &Image,
    canvas: &skia_safe::Canvas,
    width: f32,
    height: f32,
    alpha: f32,
) -> bool {
    ROWS.with_borrow_mut(|rows| {
        rows.iter_mut()
            .find(|r| &r.token == token)
            .is_some_and(|r| r.draw(canvas, width, height, alpha).is_some())
    })
}
