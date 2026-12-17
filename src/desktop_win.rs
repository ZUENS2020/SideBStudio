//! Windows tray and global shortcuts dispatch the same commands as the UI.
use super::{Studio, dispatch};
use slint::ComponentHandle;

pub(super) fn tray(u: &Studio) -> Option<tray_icon::TrayIcon> {
    use tray_icon::{menu::*, *};
    let menu = Menu::new();
    for (k, v) in [
        ("open", "打开 Side B"),
        ("toggle", "播放 / 暂停"),
        ("prev", "上一首"),
        ("next", "下一首"),
        ("quit", "退出"),
    ] {
        menu.append(&MenuItem::with_id(k, v, true, None)).ok()?;
    }
    let pixels = include_bytes!(concat!(env!("OUT_DIR"), "/tray.rgba"));
    let icon = tray_icon::Icon::from_rgba(pixels.to_vec(), 32, 32).ok()?;
    let tr = TrayIconBuilder::new()
        .with_tooltip("Side B")
        .with_menu(Box::new(menu))
        .with_icon(icon)
        .build()
        .ok()?;
    let w = u.as_weak();
    MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
        let _ = w.upgrade_in_event_loop(move |u| {
            if e.id.0 == "prev" {
                dispatch(&u, "next", -1)
            } else {
                dispatch(&u, &e.id.0, 1)
            }
        });
    }));
    Some(tr)
}
pub(super) fn shortcuts(u: &Studio) -> Option<global_hotkey::GlobalHotKeyManager> {
    use global_hotkey::{hotkey::*, *};
    let manager = GlobalHotKeyManager::new().ok()?;
    let mut ids = vec![];
    for (code, step) in [(Code::KeyJ, -1), (Code::KeyK, 0), (Code::KeyL, 1)] {
        let key = HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code);
        if manager.register(key).is_ok() {
            ids.push((key.id(), step));
        }
    }
    let w = u.as_weak();
    GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
        if e.state == HotKeyState::Pressed
            && let Some(&(_, step)) = ids.iter().find(|v| v.0 == e.id)
        {
            let _ = w.upgrade_in_event_loop(move |u| {
                dispatch(&u, if step == 0 { "toggle" } else { "next" }, step)
            });
        }
    }));
    Some(manager)
}
