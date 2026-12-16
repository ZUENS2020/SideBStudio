use slint::winit_030::{
    WinitWindowAccessor,
    winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{RDW_INVALIDATE, RDW_NOERASE, RDW_UPDATENOW, RedrawWindow},
    UI::WindowsAndMessaging::{SIZE_MINIMIZED, WM_SIZE},
};

type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: HWND, callback: Proc, id: usize, data: usize) -> i32;
    fn DefSubclassProc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT;
}

// Let winit deliver the new client size first. Paint within the same resize
// dispatch instead of leaving DWM to display an old GL buffer at a new size.
unsafe extern "system" fn resize(
    hwnd: HWND,
    message: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    let result = unsafe { DefSubclassProc(hwnd, message, w, l) };
    if message == WM_SIZE && w.0 != SIZE_MINIMIZED as usize && l.0 != 0 {
        unsafe {
            let _ = RedrawWindow(
                Some(hwnd),
                None,
                None,
                RDW_INVALIDATE | RDW_NOERASE | RDW_UPDATENOW,
            );
        }
    }
    result
}

pub fn attach(window: &slint::Window) {
    window.with_winit_window(|native| {
        if let Ok(handle) = native.window_handle()
            && let RawWindowHandle::Win32(win) = handle.as_raw()
        {
            unsafe {
                SetWindowSubclass(HWND(win.hwnd.get() as _), resize, 1, 0);
            }
        }
    });
}
