//! Windows tray actions dispatch the same commands as the UI.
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
