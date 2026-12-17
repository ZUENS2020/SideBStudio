// WGL can stretch the last presented frame while its HWND changes size.
// Let the real window clip a top-left anchored drawable instead. The child
// has no input, focus, accessibility text, or independent layout.
use super::PhysicalWindowSize;
use raw_window_handle::{RawWindowHandle, Win32WindowHandle, WindowHandle};
use std::cell::Cell;
use windows::{
    Win32::{Foundation::HWND, UI::WindowsAndMessaging::*},
    core::w,
};

pub(super) struct Drawable {
    parent: HWND,
    instance: std::num::NonZeroIsize,
    hwnd: HWND,
    size: Cell<PhysicalWindowSize>,
}

impl Drawable {
    pub fn new(parent: WindowHandle<'_>, size: PhysicalWindowSize) -> Option<Self> {
        let RawWindowHandle::Win32(wnd) = parent.as_raw() else {
            return None;
        };
        let instance = wnd.hinstance?;
        let parent = HWND(wnd.hwnd.get() as _);
        // SS_OWNERDRAW keeps STATIC from overwriting GL with a gray fill.
        // WS_DISABLED sends mouse input straight to winit's parent window.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOPARENTNOTIFY,
                w!("STATIC"),
                None,
                WS_VISIBLE | WS_CHILD | WS_DISABLED | WINDOW_STYLE(0x0000000d),
                0,
                0,
                size.width as i32,
                size.height as i32,
                Some(parent),
                None,
                None,
                None,
            )
            .ok()?
        };
        Some(Self {
            parent,
            instance,
            hwnd,
            size: Cell::new(size),
        })
    }

    pub fn handle(&self) -> WindowHandle<'_> {
        let mut handle = Win32WindowHandle::new(
            std::num::NonZeroIsize::new(self.hwnd.0 as isize).expect("valid child HWND"),
        );
        // WGL resolves its bootstrap functions using the owning module.
        handle.hinstance = Some(self.instance);
        // The surface retains this child until after glutin releases its DC.
        unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) }
    }

    pub fn fit(&self, size: PhysicalWindowSize) -> PhysicalWindowSize {
        let old = self.size.get();
        // Only grow in chunks. Reclaim unused GPU space after a substantial
        // reduction and immediately on entry to the compact player.
        let dim = |n: u32, last: u32| {
            if n > last || last - n > 768 {
                (n + 256).next_multiple_of(256)
            } else {
                last
            }
        };
        // Do not pad swap-chain buffers past the monitor when growing
        // to fullscreen. Keep the resize hysteresis for ordinary windows.
        let fills_screen = (size.width > old.width || size.height > old.height) && {
            use windows::Win32::Graphics::Gdi::{
                GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
            };
            let mut info = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            let valid = unsafe {
                let monitor = MonitorFromWindow(self.parent, MONITOR_DEFAULTTONEAREST);
                GetMonitorInfoW(monitor, &mut info).as_bool()
            };
            let r = info.rcMonitor;
            valid && size.width == (r.right - r.left) as u32
                && size.height == (r.bottom - r.top) as u32
        };
        let next = if fills_screen || (size.height.saturating_mul(3) < size.width && size.height < 520) {
            size
        } else {
            PhysicalWindowSize::new(dim(size.width, old.width), dim(size.height, old.height))
        };
        if next != old
            && unsafe {
                SetWindowPos(
                    self.hwnd,
                    None,
                    0,
                    0,
                    next.width as i32,
                    next.height as i32,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOCOPYBITS,
                )
            }
            .is_ok()
        {
            self.size.set(next);
        }
        self.size.get()
    }
}

impl Drop for Drawable {
    fn drop(&mut self) {
        unsafe {
            if GetParent(self.hwnd).ok() == Some(self.parent) {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}
