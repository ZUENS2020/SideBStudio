//! Side B's opt-in backdrop filter. Geometry is in physical pixels. Keeping
//! the input in Skia avoids any GPU readback or backing-store screenshots.
use skia_safe::{
    Canvas, ImageFilter, Point, Rect, RuntimeEffect, image_filters,
    runtime_effect::RuntimeShaderBuilder,
};
use std::cell::{Cell, RefCell};

thread_local! {
    static ATTACHED:Cell<bool> = const { Cell::new(false) };
    static ACTIVE:Cell<bool> = const { Cell::new(false) };
    static POINTER:Cell<Option<(f32,f32,bool)>> = const { Cell::new(None) };
    static SURFACES:RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
    // The three playback controls and the dock. Only the immutable filter
    // graph is shared. Each saveLayer still samples the current backdrop.
    static FILTERS: RefCell<Vec<([f32; 10], ImageFilter)>> = const { RefCell::new(Vec::new()) };
    static EFFECT:Result<RuntimeEffect,String> = RuntimeEffect::make_for_shader(include_str!("lens.sksl"),None);
    static DRAWS:Cell<u64> = const { Cell::new(0) };
}

/// Only the app's own window opts into this material. Other users of Slint
/// keep the original Gaussian backdrop path.
pub fn enable() {
    ACTIVE.set(true);
}

pub(crate) fn attached() {
    ATTACHED.set(true);
}

/// After the window is shown this also distinguishes Slint's standalone
/// software backend, which has no backdrop pass, from Skia's raster path.
pub fn available() -> bool {
    ATTACHED.get() && ACTIVE.get() && EFFECT.with(Result::is_ok) && INK.with(Option::is_some)
}

/// The pointer can cause a paint only if entering, leaving or moving over
/// glass. In particular there is no global idle animation or polling timer.
pub fn pointer(next: Option<(f32, f32, bool)>) -> bool {
    let prev = POINTER.replace(next);
    if prev == next || !ACTIVE.get() {
        return false;
    }
    SURFACES.with_borrow(|regions| {
        regions.iter().any(|r| {
            [prev, next]
                .into_iter()
                .flatten()
                .any(|(x, y, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
        })
    })
}

pub(crate) fn begin_frame() {
    if ACTIVE.get() {
        SURFACES.with_borrow_mut(Vec::clear);
    }
}

// Side B reserves white-tinted Gray8 tiles for coverage masks.
pub(crate) fn coverage_enabled() -> bool {
    ACTIVE.get()
}

pub fn draws() -> u64 {
    DRAWS.get()
}
pub fn shader_error() -> Option<String> {
    EFFECT.with(|f| f.as_ref().err().cloned())
}

pub(crate) fn filter(
    canvas: &Canvas,
    bounds: &Rect,
    radius: f32,
    thickness: f32,
    scale: f32,
    opacity: f32,
) -> Option<ImageFilter> {
    if !ACTIVE.get() || radius <= 0. || bounds.width() < 1. || bounds.height() < 1. {
        return None;
    }
    let matrix = canvas.local_to_device_as_3x3();
    let origin = matrix.map_point(Point::default());
    let local = POINTER
        .get()
        .map(|(x, y, down)| (x - origin.x, y - origin.y, down));
    let (x, y, down) = local.unwrap_or((-4096., -4096., false));
    let half = [0.5 * bounds.width(), 0.5 * bounds.height()];
    let radius = radius.min(half[0]).min(half[1]);
    // GlassPill varies its optical rim from 13px on lists to 14px on
    // album art. Keep fractional values, including on fractional DPI.
    let logical = thickness / scale;
    let pill = (12.999..=14.001).contains(&logical);
    let media = if pill { (logical - 13.).clamp(0., 1.) } else { 0. };
    let rim = thickness.min(radius * 0.78);
    let geometry = [half[0], half[1], radius, rim];
    let pointer = [x, y, if down { 1. } else { 0. }, scale];
    let key = [half[0], half[1], radius, thickness, x, y, pointer[2], scale, media, pill as u8 as f32];
    let result = FILTERS.with_borrow_mut(|filters| {
        if let Some((_, filter)) = filters.iter().find(|(k, _)| *k == key) {
            return Some(filter.clone());
        }
        let filter = EFFECT.with(|result| {
            let mut builder = RuntimeShaderBuilder::new(result.as_ref().ok()?.clone());
            builder
                .set_uniform_float("geometry", &geometry)
                .ok()?;
            builder
                .set_uniform_float("pointerInfo", &pointer)
                .ok()?;
            builder.set_uniform_float("surface", &[media, pill as u8 as f32]).ok()?;
            // Only the original content within this rounded surface and a narrow
            // band at its boundary is needed. No whole-window offscreen pass.
            // Put a small amount of diffusion underneath the large text-bearing
            // surfaces only. Icons, captions and lens edges remain full resolution.
            let sigma = if pill {
                4.8 - 2.65 * media
            } else if (15.999..=16.001).contains(&logical) || bounds.height() > 210. * scale {
                // Sheet uses 16 logical px even for a short popover. Its
                // captions must never share sharp glyphs with the page below.
                8.0
            } else if bounds.width() > 560. * scale {
                4.8
            } else {
                0.0
            } * scale;
            let input = if sigma > 0. {
                image_filters::blur((sigma, sigma), Some(skia_safe::TileMode::Clamp), None, None)
            } else {
                None
            };
            image_filters::runtime_shader_with_options(
                &builder,
                rim * 1.65 + 2. * scale,
                "source",
                input,
                false,
            )
        })?;
        if filters.len() == 4 {
            filters.remove(0);
        }
        filters.push((key, filter.clone()));
        Some(filter)
    });
    // A clear surface has no opaque shadow caster. Clip a separate soft
    // contact shadow to the exterior. It must never tint the center of a
    // transparent pill or be rebuilt as a full-window offscreen texture.
    if result.is_some() && pill {
        let shape = skia_safe::RRect::new_rect_xy(*bounds, radius, radius);
        let mut paint = skia_safe::Paint::default();
        paint.set_anti_alias(true);
        paint.set_color(skia_safe::Color::from_argb(255, 20, 20, 34));
        paint.set_alpha_f(0.135 * opacity);
        paint.set_mask_filter(skia_safe::MaskFilter::blur(
            skia_safe::BlurStyle::Normal,
            7. * scale, None,
        ));
        canvas.save();
        canvas.clip_rrect(shape, skia_safe::ClipOp::Difference, true);
        canvas.translate((0., 3. * scale));
        canvas.draw_rrect(shape, &paint);
        canvas.restore();
    }
    if result.is_some() {
        SURFACES.with_borrow_mut(|regions| {
            regions.push(Rect::from_xywh(
                origin.x,
                origin.y,
                bounds.width(),
                bounds.height(),
            ))
        });
        DRAWS.set(DRAWS.get().wrapping_add(1));
    }
    result
}

// The shared controls reserve #15161b for adaptive monochrome ink. Source
// alpha carries emphasis; the material, cover and colored controls are never
// touched. Composition is device local and doesn't copy the backdrop to RAM.
thread_local! {
    static INK: Option<skia_safe::Blender> = RuntimeEffect::make_for_blender(
        include_str!("contrast.sksl"), None
    ).ok().and_then(|e|e.make_blender(skia_safe::Data::new_empty(),None));
}

pub(crate) fn ink(brush: &i_slint_core::Brush, paint: &mut skia_safe::Paint) {
    if !ACTIVE.get() {
        return;
    }
    let c = brush.color();
    if (c.red(), c.green(), c.blue()) == (0x15, 0x16, 0x1b) {
        INK.with(|b| {
            if let Some(b) = b {
                paint.set_blender(b.clone());
            }
        });
    }
}
