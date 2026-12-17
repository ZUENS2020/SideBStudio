//! Thumbnail controls belong to Explorer. Recreate them when its button returns.
use super::{Studio, dispatch};
use slint::ComponentHandle;
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoUninitialize,
        },
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            Shell::{ITaskbarList3, THB_ICON, THB_TOOLTIP, THBN_CLICKED, THUMBBUTTON, TaskbarList},
            WindowsAndMessaging::{
                CreateIconFromResourceEx, DestroyIcon, HICON, LR_DEFAULTCOLOR,
                RegisterWindowMessageW, SM_CXSMICON, WM_COMMAND, WM_NCDESTROY,
            },
        },
    },
    core::{Result, w},
};

const PREV: u32 = 401;
const TOGGLE: u32 = 402;
const NEXT: u32 = 403;
const LIKE: u32 = 404;
const LIKE_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/like.png"));
const LIKED_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/liked.png"));
#[derive(Clone, Copy, PartialEq)]
struct State {
    playing: bool,
    liked: bool,
}
impl State {
    fn read(ui: &Studio) -> Self {
        Self {
            playing: ui.get_playing(),
            liked: ui.get_now_fav(),
        }
    }
}
const PREV_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/prev.png"));
const PLAY_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/play.png"));
const PAUSE_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pause.png"));
const NEXT_PNG: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/next.png"));
struct Bar {
    ui: slint::Weak<Studio>,
    created: u32,
    installed: Cell<Option<(HWND, State)>>,
    window: Cell<Option<HWND>>,
    retry: slint::Timer,
}
thread_local! {
    static BAR: std::cell::OnceCell<Bar> = const { std::cell::OnceCell::new() };
}

pub fn init(u: &Studio) {
    BAR.with(|slot| {
        let created = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
        let _ = slot.set(Bar {
            ui: u.as_weak(),
            created,
            installed: Cell::new(None),
            window: Cell::new(None),
            retry: slint::Timer::default(),
        });
    });
}

// Explorer may create its button before the subclass is attached. Try once
// after show, then back off only while Explorer is unavailable.
pub fn attach(hwnd: HWND) {
    BAR.with(|slot| {
        if let Some(bar) = slot.get() {
            bar.window.set(Some(hwnd));
            bar.installed.set(None);
            bar.schedule(0);
        }
    });
}

fn command(w: WPARAM, l: LPARAM) -> Option<(&'static str, i32)> {
    if l.0 != 0 || w.0 >> 16 != THBN_CLICKED as usize {
        return None;
    }
    match w.0 as u32 & 0xffff {
        PREV => Some(("next", -1)),
        TOGGLE => Some(("toggle", 0)),
        NEXT => Some(("next", 1)),
        LIKE => Some(("like-now", 0)),
        _ => None,
    }
}

pub fn handle(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> bool {
    if message < 0xc000 && !matches!(message, WM_COMMAND | WM_NCDESTROY) {
        return false;
    }
    BAR.with(|slot| {
        let Some(bar) = slot.get() else { return false };
        if bar.window.get() != Some(hwnd) {
            return false;
        }
        if message == bar.created {
            bar.installed.set(None);
            bar.schedule(0);
        } else if message == WM_NCDESTROY {
            bar.retry.stop();
            bar.window.set(None);
            bar.installed.set(None);
        } else if message == WM_COMMAND
            && let Some((key, step)) = command(w, l)
        {
            // Dispatch outside the native window procedure to avoid re-entering Slint.
            let _ = bar
                .ui
                .upgrade_in_event_loop(move |ui| dispatch(&ui, key, step));
            return true;
        }
        false
    })
}

pub fn sync(ui: &Studio) {
    let state = State::read(ui);
    BAR.with(|slot| {
        if let Some(bar) = slot.get()
            && let Some((hwnd, previous)) = bar.installed.get()
            && previous != state
            && !bar.render(hwnd, state, false)
        {
            bar.schedule(0);
        }
    });
}

impl Bar {
    fn schedule(&self, attempt: usize) {
        let Some(&delay) = [80, 250, 750, 2000, 4000].get(attempt) else {
            return;
        };
        self.retry.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(delay),
            move || {
                BAR.with(|slot| {
                    let Some(bar) = slot.get() else { return };
                    if let (Some(hwnd), Some(ui)) = (bar.window.get(), bar.ui.upgrade())
                        && ui.window().is_visible()
                        && !bar.render(hwnd, State::read(&ui), true)
                    {
                        bar.schedule(attempt + 1);
                    }
                });
            },
        );
    }
    fn render(&self, hwnd: HWND, state: State, initial: bool) -> bool {
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let result = render(hwnd, state, initial);
        if initialized.is_ok() {
            unsafe { CoUninitialize() };
        }
        match result {
            Ok(()) => {
                self.installed.set(Some((hwnd, state)));
                true
            }
            Err(error) => {
                eprintln!("Taskbar controls: {error}");
                false
            }
        }
    }
}

struct Icon(HICON);
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

fn render(hwnd: HWND, state: State, initial: bool) -> Result<()> {
    let taskbar: ITaskbarList3 =
        unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER)? };
    unsafe { taskbar.HrInit()? };
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(hwnd)) };
    let button = |id, label: &str, data: &[u8]| -> Result<(Icon, THUMBBUTTON)> {
        let icon = Icon(unsafe {
            CreateIconFromResourceEx(data, true, 0x30000, size, size, LR_DEFAULTCOLOR)?
        });
        let mut b = THUMBBUTTON {
            dwMask: THB_ICON | THB_TOOLTIP,
            iId: id,
            hIcon: icon.0,
            ..Default::default()
        };
        for (dst, ch) in b.szTip.iter_mut().zip(label.encode_utf16()) {
            *dst = ch;
        }
        Ok((icon, b))
    };
    let (_center, center) = if state.playing {
        button(TOGGLE, "暂停", PAUSE_PNG)?
    } else {
        button(TOGGLE, "播放", PLAY_PNG)?
    };
    let (_heart, heart) = if state.liked {
        button(LIKE, "取消喜欢", LIKED_PNG)?
    } else {
        button(LIKE, "添加到喜欢", LIKE_PNG)?
    };
    if initial {
        let (_prev, prev) = button(PREV, "上一首", PREV_PNG)?;
        let (_next, next) = button(NEXT, "下一首", NEXT_PNG)?;
        // Windows permits adding a toolbar once per button lifetime. A reused
        // HWND may still have the previous toolbar after restoring from tray.
        let buttons = [prev, center, next, heart];
        unsafe {
            taskbar
                .ThumbBarAddButtons(hwnd, &buttons)
                .or_else(|_| taskbar.ThumbBarUpdateButtons(hwnd, &buttons))
        }
    } else {
        unsafe { taskbar.ThumbBarUpdateButtons(hwnd, &[center, heart]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_decodes_every_icon_at_common_dpis() -> Result<()> {
        for data in [PREV_PNG, PLAY_PNG, PAUSE_PNG, NEXT_PNG, LIKE_PNG, LIKED_PNG] {
            for size in [16, 20, 24, 32] {
                let _icon = Icon(unsafe {
                    CreateIconFromResourceEx(data, true, 0x30000, size, size, LR_DEFAULTCOLOR)?
                });
            }
        }
        Ok(())
    }

    #[test]
    fn route_only_thumbnail_clicks() {
        let click = |id| WPARAM(((THBN_CLICKED << 16) | id) as usize);
        for (id, key, step) in [
            (PREV, "next", -1),
            (TOGGLE, "toggle", 0),
            (NEXT, "next", 1),
            (LIKE, "like-now", 0),
        ] {
            assert_eq!(command(click(id), LPARAM(0)), Some((key, step)));
            assert_eq!(command(WPARAM(id as usize), LPARAM(0)), None);
            assert_eq!(command(click(id), LPARAM(1)), None);
        }
        assert_eq!(command(click(999), LPARAM(0)), None);
    }
}
