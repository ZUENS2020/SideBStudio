// Copyright © SixtyFPS GmbH <info@slint.dev>
// SPDX-License-Identifier: GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0

// cSpell: ignore fboid multisampled renderbuffer Veri
#[cfg(windows)]
pub mod programs;

use std::num::NonZeroU32;
use std::{cell::RefCell, sync::Arc};

use glutin::{
    config::GetGlConfig,
    context::{ContextApi, ContextAttributesBuilder},
    display::GetGlDisplay,
    prelude::*,
    surface::{SurfaceAttributesBuilder, WindowSurface},
};
use i_slint_core::api::{GraphicsAPI, PhysicalSize as PhysicalWindowSize, Window};
use i_slint_core::graphics::{BorrowedOpenGLTexture, RequestedGraphicsAPI, RequestedOpenGLVersion};
use i_slint_core::partial_renderer::DirtyRegion;
use i_slint_core::platform::PlatformError;
use i_slint_core::renderer::DrawOutcome;

use crate::SkiaSharedContext;

// On Windows the EGL display is independent of any HWND. Start only device
// discovery here. Pixel format selection, surfaces and the context stay on
// the window thread. The first window consumes the handle exactly once.
#[cfg(windows)]
thread_local! {
    static PENDING_DISPLAY: RefCell<Option<std::thread::JoinHandle<Option<glutin::display::Display>>>> =
        const { RefCell::new(None) };
    static COVER_FRAME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// Compile the fractional, minified image path with the first wall frame.
// A cold driver otherwise specializes it in the middle of the first drag.
// The scratch target is never visible and shares the wall's GPU context.
fn warm_cover_filter(canvas: &skia_safe::Canvas) {
    use skia_safe::{AlphaType, ColorType, Data, FilterMode, MipmapMode, Paint, Rect, SamplingOptions};
    let info = crate::image_info((16, 16), ColorType::RGBA8888, AlphaType::Opaque);
    let Some(mut target) = canvas.new_surface(&info, None) else { return };
    let pixels = Data::new_copy(&[255; 16 * 16 * 4]);
    let Some(source) = skia_safe::images::raster_from_data(&info, pixels, 64)
        .and_then(|img| img.with_default_mipmaps())
    else { return };
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    target.canvas().draw_image_rect_with_sampling_options(
        &source, None, Rect::from_xywh(0.25, 0.25, 6.5, 6.5),
        SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear), &paint,
    );
}

/// Mark one frame only. A resize-originated DXGI trim during a pan stalls
/// the rendering thread, so the wall schedules retirement on exit instead.
#[cfg(windows)]
pub fn cover_frame() {
    COVER_FRAME.set(true);
}

#[cfg(windows)]
pub fn prepare_display() {
    PENDING_DISPLAY.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = std::thread::Builder::new()
                .name("egl-display".into())
                .spawn(|| {
                    let display = raw_window_handle::WindowsDisplayHandle::new();
                    // SAFETY: the Windows display handle has no borrowed pointers.
                    // No window handle or thread-bound rendering context is shared.
                    unsafe {
                        glutin::display::Display::new(
                            display.into(),
                            glutin::display::DisplayApiPreference::Egl,
                        )
                        .ok()
                    }
                })
                .ok();
        }
    });
}

/// Wraps a [`glutin::context::PossiblyCurrentContext`] and makes it not-current on drop,
/// so that no stale thread-local state remains after the context is destroyed.
struct GlutinContext(Option<glutin::context::PossiblyCurrentContext>);

impl GlutinContext {
    fn new(context: glutin::context::PossiblyCurrentContext) -> Self {
        Self(Some(context))
    }
}

impl std::ops::Deref for GlutinContext {
    type Target = glutin::context::PossiblyCurrentContext;
    fn deref(&self) -> &Self::Target {
        self.0.as_ref().unwrap()
    }
}

impl Drop for GlutinContext {
    fn drop(&mut self) {
        if let Some(context) = self.0.take()
            && let Err(e) = context.make_not_current()
        {
            i_slint_core::debug_log!(
                "Skia OpenGL Renderer: Failed to make context not current: {e}"
            );
        }
    }
}

/// This surface type renders into the given window with OpenGL, using glutin and glow libraries.
pub struct OpenGLSurface {
    fb_info: skia_safe::gpu::gl::FramebufferInfo,
    surface: RefCell<skia_safe::Surface>,
    gr_context: RefCell<skia_safe::gpu::DirectContext>,
    last_size: std::cell::Cell<PhysicalWindowSize>,
    trim_at: std::cell::Cell<Option<std::time::Instant>>,
    last_cleanup: std::cell::Cell<std::time::Instant>,
    wall_warmed: std::cell::Cell<bool>,
    glutin_context: GlutinContext,
    glutin_surface: glutin::surface::Surface<glutin::surface::WindowSurface>,
    #[cfg(windows)]
    child: Option<child::Drawable>,
}

impl super::Surface for OpenGLSurface {
    fn new(
        _shared_context: &SkiaSharedContext,
        window_handle: Arc<dyn raw_window_handle::HasWindowHandle + Send + Sync>,
        display_handle: Arc<dyn raw_window_handle::HasDisplayHandle + Send + Sync>,
        size: PhysicalWindowSize,
        requested_graphics_api: Option<RequestedGraphicsAPI>,
        _transparent: bool,
    ) -> Result<Self, PlatformError> {
        Self::new_with_config(
            window_handle,
            display_handle,
            size,
            requested_graphics_api
                .as_ref()
                .map(TryInto::try_into)
                .transpose()?,
            glutin::config::ConfigTemplateBuilder::new(),
            None,
        )
    }

    fn name(&self) -> &'static str {
        "opengl"
    }

    fn with_graphics_api(&self, callback: &mut dyn FnMut(GraphicsAPI<'_>)) {
        let api = GraphicsAPI::NativeOpenGL {
            get_proc_address: &|name| {
                self.glutin_context.display().get_proc_address(name) as *const _
            },
        };
        callback(api)
    }

    fn with_active_surface(&self, callback: &mut dyn FnMut()) -> Result<(), PlatformError> {
        self.ensure_context_current()?;
        callback();
        Ok(())
    }

    fn render(
        &self,
        _window: &Window,
        size: PhysicalWindowSize,
        callback: &dyn Fn(
            &skia_safe::Canvas,
            Option<&mut skia_safe::gpu::DirectContext>,
            u8,
        ) -> Result<Option<DirtyRegion>, PlatformError>,
        pre_present_callback: &RefCell<Option<Box<dyn FnMut()>>>,
    ) -> Result<DrawOutcome, PlatformError> {
        self.ensure_context_current()?;

        let current_context = &self.glutin_context;

        let gr_context = &mut self.gr_context.borrow_mut();

        let mut surface = self.surface.borrow_mut();

        #[cfg(windows)]
        let drawable = self.child.as_ref().map_or(size, |c| c.fit(size));
        #[cfg(not(windows))]
        let drawable = size;
        let width = drawable.width.try_into().ok();
        let height = drawable.height.try_into().ok();

        if let Some((width, height)) = width.zip(height)
            && (width != surface.width() || height != surface.height())
        {
            // WGL adopts a new drawable allocation at the next swap. Retire
            // the previous buffer before wrapping the new bottom-left origin.
            #[cfg(windows)]
            if self.child.is_some() {
                self.glutin_surface
                    .swap_buffers(current_context)
                    .map_err(|err| {
                        PlatformError::from(format!("Failed to resize WGL buffers: {err}"))
                    })?;
            }
            *surface = Self::create_internal_surface(
                self.fb_info,
                current_context,
                gr_context,
                width,
                height,
            )?;
        }

        #[cfg(windows)]
        let wall = COVER_FRAME.replace(false);
        #[cfg(not(windows))]
        let wall = false;
        // During a zoom-out the old large images, their mip levels, and the
        // incoming small tiles overlap. Let Skia keep that working set instead
        // of evicting and uploading it on every frame. This changes a limit,
        // not an allocation. The first non-wall frame restores the usual cap.
        const MIB: usize = 1024 * 1024;
        let pixels = size.width as usize * size.height as usize;
        let budget = if wall {
            (pixels * 28 + 28 * MIB).clamp(64 * MIB, 192 * MIB)
        } else {
            (pixels * 10 + 18 * MIB).clamp(32 * MIB, 96 * MIB)
        };
        if gr_context.resource_cache_limit() != budget {
            gr_context.set_resource_cache_limit(budget);
        }
        // Coalesce resize events and give the last animation frame time
        // to leave the queue. Never run driver reclamation on a frame timer.
        if crate::flow::pending_retirement() || size != self.last_size.get() {
            self.last_size.set(size);
            self.trim_at.set(Some(
                std::time::Instant::now() + std::time::Duration::from_millis(900),
            ));
        }
        // The wall has its own coalesced retirement on exit.
        if wall {
            self.trim_at.set(None);
        }
        #[cfg(windows)]
        // Retire transient playback resources before the library takes
        // their place. Regular frames do not query EGL or the DXGI device.
        if crate::flow::take_return() && !wall
            && let Some(device) = angle_device(&current_context.display())
        {
            unsafe { device.Trim() };
        }
        let skia_canvas = surface.canvas();
        if wall && !self.wall_warmed.replace(true) {
            warm_cover_filter(skia_canvas);
        }

        skia_canvas.save();
        #[cfg(windows)]
        if drawable != size {
            skia_canvas.clip_rect(
                skia_safe::Rect::from_wh(size.width as f32, size.height as f32),
                None,
                false,
            );
        }
        let result = callback(
            skia_canvas,
            Some(gr_context),
            u8::try_from(self.glutin_surface.buffer_age()).unwrap_or_default(),
        );
        skia_canvas.restore();
        result?;

        if let Some(pre_present_callback) = pre_present_callback.borrow_mut().as_mut() {
            pre_present_callback();
        }

        self.glutin_surface
            .swap_buffers(current_context)
            .map_err(|err| {
                PlatformError::from(format!(
                    "Skia OpenGL Renderer: Error swapping buffers: {err}"
                ))
            })?;

        // The byte budget alone can retain hundreds of small, obsolete lyric
        // textures along with their driver allocations. Age them after present
        // so the current frame has already touched all its reusable resources.
        // No timer wakes a paused or occluded window.
        let now = std::time::Instant::now();
        #[cfg(windows)]
        if crate::lyrics::take_upload_batch() && self.trim_at.get().is_none() {
            self.trim_at
                .set(Some(now + std::time::Duration::from_millis(850)));
        }
        if self.trim_at.get().is_some_and(|t| now >= t) {
            self.trim_at.set(None);
            gr_context.perform_deferred_cleanup(std::time::Duration::from_millis(500), None);
            #[cfg(windows)]
            if let Some(device) = angle_device(&current_context.display()) {
                unsafe { device.Trim() };
            }
        }
        let (interval, age) = if wall { (480, 620) } else { (125, 90) };
        if now.duration_since(self.last_cleanup.get()) >= std::time::Duration::from_millis(interval) {
            self.last_cleanup.set(now);
            gr_context.perform_deferred_cleanup(std::time::Duration::from_millis(age), None);
        }
        Ok(DrawOutcome::Success)
    }

    fn resize_event(&self, size: PhysicalWindowSize) -> Result<(), PlatformError> {
        self.ensure_context_current()?;

        if let Some((width, height)) = size.width.try_into().ok().zip(size.height.try_into().ok()) {
            self.glutin_surface
                .resize(&self.glutin_context, width, height);
        }

        Ok(())
    }

    fn bits_per_pixel(&self) -> Result<u8, PlatformError> {
        let config = self.glutin_context.config();
        let rgb_bits = match config.color_buffer_type() {
            Some(glutin::config::ColorBufferType::Rgb {
                r_size,
                g_size,
                b_size,
            }) => r_size + g_size + b_size,
            other => {
                return Err(format!(
                    "Skia OpenGL Renderer: unsupported color buffer {other:?} encountered"
                )
                .into());
            }
        };
        Ok(rgb_bits + config.alpha_size())
    }

    fn import_opengl_texture(
        &self,
        canvas: &skia_safe::Canvas,
        BorrowedOpenGLTexture {
            texture_id,
            size,
            origin,
            ..
        }: &BorrowedOpenGLTexture,
    ) -> Option<skia_safe::Image> {
        unsafe {
            let mut texture_info = skia_safe::gpu::gl::TextureInfo::from_target_and_id(
                glow::TEXTURE_2D,
                texture_id.get(),
            );
            texture_info.format = glow::RGBA8;
            let backend_texture = skia_safe::gpu::backend_textures::make_gl(
                (size.width as _, size.height as _),
                skia_safe::gpu::Mipmapped::No,
                texture_info,
                "Borrowed GL texture",
            );
            skia_safe::image::Image::from_texture(
                canvas.recording_context().as_mut().unwrap(),
                &backend_texture,
                match origin {
                    i_slint_core::graphics::BorrowedOpenGLTextureOrigin::TopLeft => {
                        skia_safe::gpu::SurfaceOrigin::TopLeft
                    }
                    i_slint_core::graphics::BorrowedOpenGLTextureOrigin::BottomLeft => {
                        skia_safe::gpu::SurfaceOrigin::BottomLeft
                    }
                    _ => unimplemented!(
                        "internal error: missing implementation for BorrowedOpenGLTextureOrigin"
                    ),
                },
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Unpremul,
                crate::sampled_texture_color_space(crate::TextureEncoding::Unorm),
            )
        }
    }

    fn free_gpu_resources(&self) {
        if self.ensure_context_current().is_ok() {
            self.gr_context.borrow_mut().free_gpu_resources();
        }
    }
}

impl OpenGLSurface {
    pub fn new_with_config(
        window_handle: Arc<dyn raw_window_handle::HasWindowHandle>,
        display_handle: Arc<dyn raw_window_handle::HasDisplayHandle>,
        size: PhysicalWindowSize,
        requested_opengl_version: Option<RequestedOpenGLVersion>,
        config_builder: glutin::config::ConfigTemplateBuilder,
        config_filter: Option<&dyn Fn(&glutin::config::Config) -> bool>,
    ) -> Result<Self, PlatformError> {
        let width: std::num::NonZeroU32 = size.width.try_into().map_err(|_| {
            format!(
                "Attempting to create window surface with an invalid width: {}",
                size.width
            )
        })?;
        let height: std::num::NonZeroU32 = size.height.try_into().map_err(|_| {
            format!(
                "Attempting to create window surface with an invalid height: {}",
                size.height
            )
        })?;

        let window_handle = window_handle
            .window_handle()
            .map_err(|e| format!("error obtaining window handle for skia opengl renderer: {e}"))?;
        let display_handle = display_handle
            .display_handle()
            .map_err(|e| format!("error obtaining display handle for skia opengl renderer: {e}"))?;

        #[cfg(windows)]
        let child = child::Drawable::new(window_handle, size);
        #[cfg(windows)]
        let window_handle = child.as_ref().map_or(window_handle, |c| c.handle());
        let (current_glutin_context, glutin_surface) = Self::init_glutin(
            window_handle,
            display_handle,
            width,
            height,
            requested_opengl_version,
            config_builder,
            config_filter,
        )?;

        glutin_surface.resize(&current_glutin_context, width, height);

        let gl = unsafe {
            glow::Context::from_loader_function_cstr(|name| {
                current_glutin_context.display().get_proc_address(name) as *const _
            })
        };

        #[cfg(windows)]
        programs::attach(&current_glutin_context.display());

        let fb_info = {
            use glow::HasContext;

            let fboid = unsafe { gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING) };

            skia_safe::gpu::gl::FramebufferInfo {
                fboid: fboid.try_into().map_err(|_| {
                    "Skia Renderer: Internal error, framebuffer binding returned signed id"
                        .to_string()
                })?,
                format: skia_safe::gpu::gl::Format::RGBA8.into(),
                ..Default::default()
            }
        };

        #[cfg(windows)]
        if let Some(device) = angle_device(&current_glutin_context.display()) {
            // Limit queued presents, keeping the window responsive under GPU load.
            let _ = unsafe { device.SetMaximumFrameLatency(1) };
        }
        let gl_interface = skia_safe::gpu::gl::Interface::new_load_with_cstr(|name| {
            current_glutin_context.display().get_proc_address(name) as *const _
        })
        .ok_or_else(|| {
            "Skia Renderer: Internal Error: Could not create OpenGL Interface".to_string()
        })?;

        let mut options = skia_safe::gpu::ContextOptions::new();
        #[cfg(windows)]
        {
            options.minimum_staging_buffer_size = 64 * 1024;
            options.buffer_map_threshold = i32::MAX;
            options.reduced_shader_variations = true;
        }
        if resolves_multisampled_r8_on_cpu(&gl) {
            options.internal_multisample_count = 0;
        }
        let mut gr_context =
            skia_safe::gpu::direct_contexts::make_gl(gl_interface, Some(&options)).ok_or_else(|| {
                "Skia Renderer: Internal Error: Could not create Skia Direct Context from GL interface".to_string()
            })?;

        let width: i32 = size.width.try_into().map_err(|e| {
                format!("Attempting to create window surface with width that doesn't fit into non-zero i32: {e}")
            })?;
        let height: i32 = size.height.try_into().map_err(|e| {
                format!(
                    "Attempting to create window surface with height that doesn't fit into non-zero i32: {e}"
                )
            })?;

        let surface = Self::create_internal_surface(
            fb_info,
            &current_glutin_context,
            &mut gr_context,
            width,
            height,
        )?
        .into();

        Ok(Self {
            fb_info,
            surface,
            gr_context: RefCell::new(gr_context),
            last_size: std::cell::Cell::new(size),
            trim_at: std::cell::Cell::new(Some(
                std::time::Instant::now() + std::time::Duration::from_millis(900),
            )),
            last_cleanup: std::cell::Cell::new(std::time::Instant::now()),
            wall_warmed: std::cell::Cell::new(false),
            glutin_context: GlutinContext::new(current_glutin_context),
            glutin_surface,
            #[cfg(windows)]
            child,
        })
    }

    fn init_glutin(
        _window_handle: raw_window_handle::WindowHandle<'_>,
        _display_handle: raw_window_handle::DisplayHandle<'_>,
        width: NonZeroU32,
        height: NonZeroU32,
        requested_opengl_version: Option<RequestedOpenGLVersion>,
        config_template_builder: glutin::config::ConfigTemplateBuilder,
        config_filter: Option<&dyn Fn(&glutin::config::Config) -> bool>,
    ) -> Result<
        (
            glutin::context::PossiblyCurrentContext,
            glutin::surface::Surface<glutin::surface::WindowSurface>,
        ),
        PlatformError,
    > {
        core::cfg_select! {
            target_os = "macos" => {
                let display_api_preference = glutin::display::DisplayApiPreference::Cgl;
            }
            not(target_family = "windows") => {
                let display_api_preference = glutin::display::DisplayApiPreference::Egl;
            }
            _ => {
                let display_api_preference = glutin::display::DisplayApiPreference::EglThenWgl(Some(_window_handle.as_raw()));
            }
        }

        #[cfg(windows)]
        let prepared = PENDING_DISPLAY
            .with_borrow_mut(Option::take)
            .and_then(|task| task.join().ok().flatten());
        #[cfg(not(windows))]
        let prepared: Option<glutin::display::Display> = None;
        let gl_display = if let Some(display) = prepared {
            display
        } else {
            unsafe {
                glutin::display::Display::new(_display_handle.as_raw(), display_api_preference)
                    .map_err(|glutin_error| {
                        format!(
                            "Error creating glutin display for native display {:?}: {}",
                            _display_handle.as_raw(),
                            glutin_error
                        )
                    })?
            }
        };

        // On macOS, there's only one GL config and that's initialized based on the values in the config template
        // builder. So if that one has transparency enabled, it'll show up in the config, and will be set on the
        // context later. So we must enable it here, there's no way of enabling it later.
        // On EGL/GLX/WGL there are system provided configs that may or may not support transparency. Here in case
        // the system doesn't support transparency, we want to fall back to a config that doesn't - better than not
        // rendering anything at all. So we don't want to limit the configurations we get to see early on.
        // Commented out due to https://github.com/rust-windowing/glutin/issues/1640
        #[cfg(target_os = "macos")]
        let config_template_builder = config_template_builder.with_transparency(true);

        // Upstream advises to use this only on Windows.
        #[cfg(target_family = "windows")]
        let config_template_builder =
            config_template_builder.compatible_with_native_window(_window_handle.as_raw());

        let config_template = config_template_builder.build();

        let config = unsafe {
            gl_display
                .find_configs(config_template)
                .map_err(|e| format!("Could not find valid OpenGL display configurations: {e}"))?
                .filter(|config| {
                    config_filter
                        .as_ref()
                        .is_none_or(|filter_fn| filter_fn(config))
                })
                .reduce(|accum, config| {
                    let transparency_check = config.supports_transparency().unwrap_or(false)
                        & !accum.supports_transparency().unwrap_or(false);

                    if transparency_check || config.num_samples() < accum.num_samples() {
                        config
                    } else {
                        accum
                    }
                })
                .ok_or("Unable to find suitable GL config")?
        };

        let requested_opengl_version =
            requested_opengl_version.unwrap_or(RequestedOpenGLVersion::OpenGLES(Some((3, 0))));
        let preferred_context_attributes = match requested_opengl_version {
            RequestedOpenGLVersion::OpenGL(version) => {
                let version =
                    version.map(|(major, minor)| glutin::context::Version { major, minor });
                ContextAttributesBuilder::new()
                    .with_context_api(ContextApi::OpenGl(version))
                    .build(Some(_window_handle.as_raw()))
            }
            RequestedOpenGLVersion::OpenGLES(version) => {
                let version =
                    version.map(|(major, minor)| glutin::context::Version { major, minor });

                ContextAttributesBuilder::new()
                    .with_context_api(ContextApi::Gles(version))
                    .build(Some(_window_handle.as_raw()))
            }
        };

        let gles2_fallback_context_attributes = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(Some(glutin::context::Version {
                major: 2,
                minor: 0,
            })))
            .build(Some(_window_handle.as_raw()));

        let fallback_context_attributes =
            ContextAttributesBuilder::new().build(Some(_window_handle.as_raw()));

        let not_current_gl_context = unsafe {
            gl_display
                .create_context(&config, &preferred_context_attributes)
                .or_else(|_| gl_display.create_context(&config, &gles2_fallback_context_attributes))
                .or_else(|_| gl_display.create_context(&config, &fallback_context_attributes))
                .map_err(|e| format!("Error creating OpenGL context: {e}"))
        }?;

        let attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
            _window_handle.as_raw(),
            width,
            height,
        );

        let surface = unsafe {
            config
                .display()
                .create_window_surface(&config, &attrs)
                .map_err(|e| format!("Error creating OpenGL window surface: {e}"))?
        };

        let context = not_current_gl_context.make_current(&surface)
            .map_err(|glutin_error: glutin::error::Error| -> PlatformError {
                format!("Skia Renderer: Failed to make newly created OpenGL context current: {glutin_error}")
                .into()
        })?;

        // Align the GL layer to the top-left, so that resizing only invalidates the bottom/right
        // part of the window.
        #[cfg(target_os = "macos")]
        if let raw_window_handle::RawWindowHandle::AppKit(raw_window_handle::AppKitWindowHandle {
            ns_view,
            ..
        }) = _window_handle.as_raw()
        {
            let ns_view: &objc2_app_kit::NSView = unsafe { ns_view.cast().as_ref() };
            ns_view.setLayerContentsPlacement(objc2_app_kit::NSViewLayerContentsPlacement::TopLeft);
        }

        // Sanity check, as all this might succeed on Windows without working GL drivers, but this will fail:
        if context
            .display()
            .get_proc_address(&std::ffi::CString::new("glCreateShader").unwrap())
            .is_null()
        {
            return Err(
                "Failed to initialize OpenGL driver: Could not locate glCreateShader symbol"
                    .to_string()
                    .into(),
            );
        }

        // Try to default to vsync and ignore if the driver doesn't support it.
        surface
            .set_swap_interval(
                &context,
                glutin::surface::SwapInterval::Wait(NonZeroU32::new(1).unwrap()),
            )
            .ok();

        Ok((context, surface))
    }

    fn create_internal_surface(
        fb_info: skia_safe::gpu::gl::FramebufferInfo,
        gl_context: &glutin::context::PossiblyCurrentContext,
        gr_context: &mut skia_safe::gpu::DirectContext,
        width: i32,
        height: i32,
    ) -> Result<skia_safe::Surface, PlatformError> {
        let config = gl_context.config();

        let backend_render_target = skia_safe::gpu::backend_render_targets::make_gl(
            (width, height),
            Some(config.num_samples() as _),
            config.stencil_size() as _,
            fb_info,
        );
        match skia_safe::gpu::surfaces::wrap_backend_render_target(
            gr_context,
            &backend_render_target,
            skia_safe::gpu::SurfaceOrigin::BottomLeft,
            skia_safe::ColorType::RGBA8888,
            crate::attachment_color_space(crate::TextureEncoding::Unorm),
            None,
        ) {
            Some(surface) => Ok(surface),
            None => Err(
                "Skia OpenGL Renderer: Failed to allocate internal backend rendering target".into(),
            ),
        }
    }

    fn ensure_context_current(&self) -> Result<(), PlatformError> {
        if !self.glutin_context.is_current() {
            self.glutin_context
                .make_current(&self.glutin_surface)
                .map_err(|glutin_error| -> PlatformError {
                    format!("Skia Renderer: Error making context current: {glutin_error}").into()
                })?;
        }
        Ok(())
    }
}

impl Drop for OpenGLSurface {
    fn drop(&mut self) {
        // Make sure that the context is current before Skia calls glDelete***
        // In the event that this fails for some reason (lost GL context), convey that to Skia so that it doesn't try to call
        // glDelete***
        if self.ensure_context_current().is_err() {
            i_slint_core::debug_log!(
                "Skia OpenGL Renderer warning: Failed to make context current for destruction - considering context abandoned."
            );
            self.gr_context.borrow_mut().abandon();
        }
    }
}

/// NXP's i.MX8 GL drivers resolve a multisampled GL_R8 renderbuffer on the CPU,
/// which takes about 150 ms at 512x1024.
/// Skia's atlas for anti-aliased paths is such a renderbuffer, resolved every frame,
/// unless it's a GLES context with a multisampled-render-to-texture extension.
fn resolves_multisampled_r8_on_cpu(gl: &glow::Context) -> bool {
    use glow::HasContext;

    let vendor = unsafe { gl.get_parameter_string(glow::VENDOR) };
    if !vendor.contains("Vivante") && !vendor.contains("VeriSilicon") {
        return false;
    }
    let extensions = gl.supported_extensions();
    let renders_to_texture = gl.version().is_embedded
        && (extensions.contains("GL_EXT_multisampled_render_to_texture")
            || extensions.contains("GL_IMG_multisampled_render_to_texture"));
    !renders_to_texture
}

#[cfg(windows)]
mod child;

#[cfg(windows)]
fn angle_device(
    display: &glutin::display::Display,
) -> Option<windows::Win32::Graphics::Dxgi::IDXGIDevice3> {
    use glutin::display::{AsRawDisplay, RawDisplay};
    use windows::core::{IUnknown, Interface};
    let RawDisplay::Egl(egl) = display.raw_display() else {
        return None;
    };
    type Query = unsafe extern "system" fn(*mut std::ffi::c_void, i32, *mut isize) -> u32;
    let query = |name: &std::ffi::CStr| {
        let ptr = display.get_proc_address(name);
        if ptr.is_null() {
            return None;
        }
        Some(unsafe { std::mem::transmute::<*const std::ffi::c_void, Query>(ptr) })
    };
    // EGL_EXT_device_query exposes a borrowed D3D11 device. QueryInterface
    // takes its own reference to IDXGIDevice3. Never release ANGLE's pointer.
    const EGL_DEVICE_EXT: i32 = 0x322C;
    const EGL_D3D11_DEVICE_ANGLE: i32 = 0x33A1;
    let mut dev = 0;
    let mut raw = 0;
    unsafe {
        if query(c"eglQueryDisplayAttribEXT")?(egl.cast_mut(), EGL_DEVICE_EXT, &mut dev) == 0
            || dev == 0
        {
            return None;
        }
        if query(c"eglQueryDeviceAttribEXT")?(dev as _, EGL_D3D11_DEVICE_ANGLE, &mut raw) == 0 {
            return None;
        }
        IUnknown::from_raw_borrowed(&(raw as _))?.cast().ok()
    }
}
