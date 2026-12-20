use slint::ComponentHandle;
use slint::winit_030::{
    WinitWindowAccessor,
    winit::raw_window_handle::{HasWindowHandle, RawWindowHandle},
};
use std::cell::{Cell, OnceCell};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{RDW_INVALIDATE, RDW_NOERASE, RDW_UPDATENOW, RedrawWindow},
    UI::WindowsAndMessaging::*,
};

type Proc = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM, usize, usize) -> LRESULT;
#[link(name = "comctl32")]
unsafe extern "system" {
    fn SetWindowSubclass(hwnd: HWND, callback: Proc, id: usize, data: usize) -> i32;
    fn DefSubclassProc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT;
}

thread_local! {
    static UI: OnceCell<slint::Weak<super::Studio>> = const { OnceCell::new() };
    static PRESS: Cell<Option<(i32,i32,i32)>> = const { Cell::new(None) };
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetDoubleClickTime() -> u32;
}

fn point(lp: LPARAM) -> (i32, i32) {
    (lp.0 as i16 as i32, (lp.0 >> 16) as i16 as i32)
}

fn caption(hwnd: HWND, lp: LPARAM) -> bool {
    UI.with(|slot| {
        let Some(ui) = slot.get().and_then(|w| w.upgrade()) else {
            return false;
        };
        if !ui.get_native_caption() {
            return false;
        }
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
            return false;
        }
        let (x, y) = point(lp);
        let scale = ui.window().scale_factor();
        let inset = if ui.get_page() == 4 || unsafe { IsZoomed(hwnd) }.as_bool() {
            0.
        } else {
            10.
        };
        // Keep both floating islands clickable. The transparent part of
        // the top fade below the drag strip belongs to the cover wall.
        let (left, right, height) = match ui.get_page() {
            12 if ui.get_wall_active() => (112., ui.get_wall_tools_inset(), 60.),
            2 => (224., 256., 42.),
            4 => (80., 90., 42.),
            _ => (80., 210., 42.),
        };
        (x - rect.left) as f32 >= left * scale
            && (rect.right - x) as f32 >= right * scale
            && (inset * scale..height * scale).contains(&((y - rect.top) as f32))
    })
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
    if message == WM_NCHITTEST && caption(hwnd, l) {
        return LRESULT(HTCAPTION as isize);
    }
    if message == WM_MOVING {
        PRESS.set(None);
    }
    if message == WM_NCLBUTTONDOWN && w.0 == HTCAPTION as usize {
        // Native caption hits carry real screen coordinates. Bypass winit's
        // synthetic mouse move to (0,0), which briefly resets the cursor.
        if caption(hwnd, l) {
            let now = unsafe { GetMessageTime() };
            let (x, y) = point(l);
            let last = PRESS.replace(Some((now, x, y)));
            if last.is_some_and(|(t, a, b)| {
                now.wrapping_sub(t) as u32 <= unsafe { GetDoubleClickTime() }
                    && (x - a).abs() <= 4
                    && (y - b).abs() <= 4
            }) {
                PRESS.set(None);
                UI.with(|slot| {
                    if let Some(w) = slot.get() {
                        let _ = w.upgrade_in_event_loop(|u| {
                            if u.get_page() == 4 {
                                super::dispatch(&u, "restore", 0)
                            } else {
                                u.window().set_maximized(!u.window().is_maximized());
                            }
                        });
                    }
                });
                return LRESULT(0);
            }
            return unsafe { DefWindowProcW(hwnd, message, w, l) };
        }
    }
    if super::taskbar::handle(hwnd, message, w, l) {
        return LRESULT(0);
    }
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

pub fn attach(ui: &super::Studio) {
    UI.with(|slot| {
        let _ = slot.set(ui.as_weak());
    });
    // On startup show() can precede HWND creation. Await the real window
    // on each show, and release the native handle before the next hide.
    let weak = ui.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(ui) = weak.upgrade() else { return };
        let Ok(native) = ui.window().winit_window().await else {
            return;
        };
        if let Ok(handle) = native.window_handle()
            && let RawWindowHandle::Win32(win) = handle.as_raw()
        {
            let hwnd = HWND(win.hwnd.get() as _);
            if unsafe { SetWindowSubclass(hwnd, resize, 1, 0) } != 0 {
                super::taskbar::attach(hwnd);
            }
        }
    });
}
