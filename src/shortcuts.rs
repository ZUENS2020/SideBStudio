//! Shortcut slots alternate between application and system bindings.
use super::*;
use serde::{Deserialize, Serialize};
use std::rc::Rc;
#[derive(Clone, Serialize, Deserialize)]
struct Settings {
    global: bool,
    media: bool,
    bindings: [String; 18],
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            global: cfg!(windows),
            media: false,
            bindings: [
                "Space",
                "Ctrl+Alt+K",
                "Left",
                "Ctrl+Alt+J",
                "Right",
                "Ctrl+Alt+L",
                "Ctrl+Up",
                "",
                "Ctrl+Down",
                "",
                "Ctrl+M",
                "",
                "Ctrl+L",
                "",
                "Ctrl+D",
                "",
                "Ctrl+T",
                "",
            ]
            .map(String::from),
        }
    }
}

fn chord(text: &str, ctrl: bool, alt: bool, shift: bool) -> Option<String> {
    use slint::platform::Key;
    let mut chars = text.chars();
    let c = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let mut key = String::new();
    if ctrl {
        key.push_str("Ctrl+")
    }
    if alt {
        key.push_str("Alt+")
    }
    if shift {
        key.push_str("Shift+")
    }
    if c.is_ascii_alphanumeric() {
        key.push(c.to_ascii_uppercase())
    } else if c == ' ' {
        key.push_str("Space")
    } else {
        let (_, name) = [
            (Key::LeftArrow, "Left"),
            (Key::RightArrow, "Right"),
            (Key::UpArrow, "Up"),
            (Key::DownArrow, "Down"),
            (Key::F1, "F1"),
            (Key::F2, "F2"),
            (Key::F3, "F3"),
            (Key::F4, "F4"),
            (Key::F5, "F5"),
            (Key::F6, "F6"),
            (Key::F7, "F7"),
            (Key::F8, "F8"),
            (Key::F9, "F9"),
            (Key::F10, "F10"),
            (Key::F11, "F11"),
            (Key::F12, "F12"),
        ]
        .into_iter()
        .find(|(k, _)| char::from(*k) == c)?;
        key.push_str(name);
    }
    Some(key)
}

impl Settings {
    fn bind(&mut self, slot: usize, key: String) -> Result<(), &'static str> {
        if !key.is_empty() {
            if slot % 2 == 1 && !key.contains("Ctrl+") && !key.contains("Alt+") {
                return Err("全局快捷键需要包含 Ctrl 或 Alt");
            }
            if matches!(
                key.as_str(),
                "Ctrl+A" | "Up" | "Down" | "L" | "F" | "Alt+F4" | "F11"
            ) {
                return Err("此键位已用于导航或选择");
            }
            if self
                .bindings
                .iter()
                .enumerate()
                .any(|(i, k)| i != slot && k == &key)
            {
                return Err("该快捷键已分配，请先清除原键位");
            }
        }
        self.bindings[slot] = key;
        Ok(())
    }
}

fn run(u: &Studio, action: usize) {
    match action {
        0 => dispatch(u, "toggle", 0),
        1 => dispatch(u, "next", -1),
        2 => dispatch(u, "next", 1),
        3 | 4 => dispatch(
            u,
            "volume",
            ((u.get_volume() * 100.).round() as i32 + if action == 3 { 5 } else { -5 })
                .clamp(0, 100),
        ),
        5 => {
            if u.get_page() == 4 {
                dispatch(u, "restore", 0)
            } else {
                dispatch(u, "page", 4)
            }
        }
        6 => dispatch(u, "like-now", 0),
        7 => {
            if u.get_page() == 4 {
                dispatch(u, "restore", 0)
            }
            if u.get_page() != 2 {
                dispatch(u, "listen", 0);
                u.set_show_words(true)
            } else if u.get_panel() {
                u.set_panel(false);
                u.set_show_words(true)
            } else {
                u.set_show_words(!u.get_show_words())
            }
        }
        8 => dispatch(u, "translation", 0),
        9 => {
            if u.get_playing() {
                dispatch(u, "toggle", 0)
            }
            if APP.with_borrow(|a| a.d.current().is_some()) {
                dispatch(u, "seek", 0)
            }
        }
        _ => {}
    }
}

#[derive(Default)]
struct SystemKeys {
    #[cfg(windows)]
    manager: Option<global_hotkey::GlobalHotKeyManager>,
    #[cfg(windows)]
    active: Vec<(global_hotkey::hotkey::HotKey, usize)>,
}

impl SystemKeys {
    #[cfg(windows)]
    fn install(&mut self, s: &Settings) -> Vec<String> {
        let mut failed = Vec::new();
        if self.manager.is_none() && (s.global || s.media) {
            self.manager = global_hotkey::GlobalHotKeyManager::new().ok();
        }
        let manager = self.manager.as_ref();
        if let Some(m) = manager {
            for (key, _) in self.active.drain(..) {
                let _ = m.unregister(key);
            }
        }
        let mut register = |name: &str, action: usize| {
            if let Some(m) = manager
                && let Ok(key) = name.parse()
                && m.register(key).is_ok()
            {
                self.active.push((key, action));
            } else {
                failed.push(name.to_owned())
            }
        };
        if s.global {
            for (i, pair) in s.bindings.chunks_exact(2).enumerate() {
                if !pair[1].is_empty() {
                    register(&pair[1], i);
                }
            }
        }
        if s.media {
            for (name, i) in [
                ("MediaPlayPause", 0),
                ("MediaTrackPrevious", 1),
                ("MediaTrackNext", 2),
                ("MediaStop", 9),
            ] {
                register(name, i)
            }
        }
        failed
    }
    #[cfg(not(windows))]
    fn install(&mut self, _: &Settings) -> Vec<String> {
        Vec::new()
    }
}

struct Controller {
    settings: Settings,
    system: SystemKeys,
    test: bool,
}
impl Controller {
    fn refresh(&mut self, u: &Studio) {
        let s = &self.settings;
        let failures = if self.test {
            Vec::new()
        } else {
            self.system.install(s)
        };
        let mut labels = Vec::new();
        for key in &s.bindings {
            let label = if key.is_empty() {
                "—".to_string()
            } else {
                key.replace("Space", "空格")
                    .replace("Left", "←")
                    .replace("Right", "→")
                    .replace("Up", "↑")
                    .replace("Down", "↓")
                    .replace("+", " + ")
            };
            labels.push(slint::SharedString::from(if failures.contains(key) {
                format!("⚠ {label}")
            } else {
                label
            }));
        }
        u.set_key_labels(ModelRc::new(VecModel::from(labels)));
        u.set_global_keys(s.global);
        u.set_media_keys(s.media);
        u.set_key_note(if failures.is_empty() {
            "".into()
        } else {
            format!("未能注册，可能已被占用：{}", failures.join("、")).into()
        });
    }
    fn save(&mut self, u: &Studio, next: Settings) {
        if platform::save_json(&home().join("shortcuts.json"), &next).is_err() {
            u.set_key_note("无法保存快捷键设置".into());
            return;
        }
        self.settings = next;
        u.set_recording(-1);
        self.refresh(u);
    }
    fn configure(&mut self, u: &Studio, i: i32) {
        let mut next = self.settings.clone();
        match i {
            -1 => next.global = !next.global,
            -2 => next.media = !next.media,
            -3 => next = Settings::default(),
            -4 if u.get_recording() >= 0 => next.bindings[u.get_recording() as usize].clear(),
            0..=17 => {
                u.set_key_note("".into());
                u.set_recording(if u.get_recording() == i { -1 } else { i });
                return;
            }
            _ => return,
        }
        self.save(u, next);
    }
}
pub(super) fn connect(u: &Studio, test: bool) {
    let settings = std::fs::read(home().join("shortcuts.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let state = Rc::new(RefCell::new(Controller {
        settings,
        system: SystemKeys::default(),
        test,
    }));
    state.borrow_mut().refresh(u);
    let weak = u.as_weak();
    let config = state.clone();
    u.on_configure_key(move |i| {
        if let Some(u) = weak.upgrade() {
            config.borrow_mut().configure(&u, i)
        }
    });
    #[cfg(windows)]
    if !test {
        use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
        let weak = u.as_weak();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                let _ = weak.upgrade_in_event_loop(move |u| u.invoke_system_key(event.id as i32));
            }
        }));
        let weak = u.as_weak();
        let system = state.clone();
        u.on_system_key(move |id| {
            let Some(u) = weak.upgrade() else { return };
            let action = system
                .borrow()
                .system
                .active
                .iter()
                .find(|(key, _)| key.id() == id as u32)
                .map(|(_, i)| *i);
            if let Some(action) = action {
                if u.get_recording() < 0 {
                    run(&u, action)
                } else {
                    u.set_key_note("该快捷键已在使用".into())
                }
            }
        });
    }
    let weak = u.as_weak();
    u.on_shortcut(move |text, ctrl, alt, shift, repeat| {
        let Some(u) = weak.upgrade() else {
            return false;
        };
        let Some(key) = chord(&text, ctrl, alt, shift) else {
            return false;
        };
        let slot = u.get_recording();
        if slot >= 0 {
            if !repeat {
                let mut next = state.borrow().settings.clone();
                match next.bind(slot as usize, key) {
                    Ok(()) => state.borrow_mut().save(&u, next),
                    Err(msg) => u.set_key_note(msg.into()),
                }
            }
            return true;
        }
        let action = state
            .borrow()
            .settings
            .bindings
            .chunks_exact(2)
            .position(|pair| pair[0] == key);
        if let Some(i) = action {
            if !repeat || matches!(i, 3 | 4) {
                run(&u, i)
            }
            return true;
        }
        false
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overrides_are_unique_and_persist_after_clearing() {
        let mut s = Settings::default();
        let q = chord("q", true, true, false).unwrap();
        s.bind(1, q.clone()).unwrap();
        assert!(s.bind(0, q.clone()).is_err());
        assert_eq!(s.bindings[0], "Space");
        s.bind(1, String::new()).unwrap();
        s.bind(0, q.clone()).unwrap();
        let loaded: Settings = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(loaded.bindings[0], q);
        assert_eq!(loaded.bindings[1], "");
    }
    #[test]
    fn reserve_navigation_and_avoid_global_typing_keys() {
        let mut s = Settings::default();
        for key in ["Up", "Down", "F11", "Ctrl+A", "Alt+F4"] {
            assert!(s.bind(0, key.into()).is_err());
        }
        for key in ["Q", "Space", "Shift+Q"] {
            assert!(s.bind(1, key.into()).is_err());
        }
        assert_eq!(chord(" ", false, false, false).as_deref(), Some("Space"));
        assert_eq!(chord("M", true, false, false).as_deref(), Some("Ctrl+M"));
        assert!(chord("abc", true, false, false).is_none());
    }
    #[cfg(windows)]
    #[test]
    fn windows_can_parse_default_bindings_and_media_keys() {
        let s = Settings::default();
        for name in s
            .bindings
            .iter()
            .map(String::as_str)
            .filter(|s| !s.is_empty())
            .chain([
                "MediaPlayPause",
                "MediaTrackPrevious",
                "MediaTrackNext",
                "MediaStop",
            ])
        {
            assert!(
                name.parse::<global_hotkey::hotkey::HotKey>().is_ok(),
                "{name}"
            );
        }
    }
}
