//! Winit delivers an OS drop one path at a time. Resolve the destination once,
//! at release, so pointer movement during a batch cannot redirect the copy.
use super::*;
use slint::winit_030::winit::event::WindowEvent;
use std::{path::PathBuf, rc::Rc};

#[derive(Default)]
pub struct FileDrop {
    hover: Timer,
    finish: Timer,
    paths: Rc<RefCell<Vec<PathBuf>>>,
    destination: Option<String>,
}

#[cfg(windows)]
fn target(u: &Studio) -> Option<i32> {
    use slint::winit_030::WinitWindowAccessor;
    use windows::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut p = POINT::default();
    // Winit's DroppedFile event carries a path but no client coordinates.
    unsafe { GetCursorPos(&mut p) }.ok()?;
    let origin = u
        .window()
        .with_winit_window(|w| w.inner_position().ok())
        .flatten()?;
    let scale = u.window().scale_factor();
    Some(u.invoke_drop_at(
        (p.x - origin.x) as f32 / scale,
        (p.y - origin.y) as f32 / scale,
    ))
}
#[cfg(not(windows))]
fn target(_: &Studio) -> Option<i32> {
    None
}

fn destination(u: &Studio) -> i32 {
    target(u).unwrap_or_else(|| u.invoke_active_target())
}

impl FileDrop {
    fn leave(&self, u: &Studio) {
        self.hover.stop();
        u.set_drop_folder(-2);
    }
    pub fn handle(&mut self, u: &Studio, event: &WindowEvent) {
        match event {
            WindowEvent::HoveredFile(_) if !self.hover.running() => {
                u.set_drop_folder(destination(u));
                let weak = u.as_weak();
                self.hover
                    .start(TimerMode::Repeated, Duration::from_millis(35), move || {
                        if let Some(u) = weak.upgrade() {
                            let i = destination(&u);
                            if u.get_drop_folder() != i {
                                u.set_drop_folder(i);
                            }
                        }
                    });
            }
            WindowEvent::HoveredFileCancelled => self.leave(u),
            WindowEvent::DroppedFile(path) => {
                self.leave(u);
                let i = destination(u);
                self.push(u, i, path.clone());
            }
            _ => {}
        }
    }

    pub(crate) fn push(&mut self, u: &Studio, i: i32, path: PathBuf) {
        if self.paths.borrow().is_empty() {
            if i < -1 {
                return;
            }
            self.destination = u.get_sources().row_data(i as usize).map(|v| v.path.into());
        }
        self.paths.borrow_mut().push(path);
        let dest = self.destination.clone();
        let files = self.paths.clone();
        let weak = u.as_weak();
        self.finish.start(
            TimerMode::SingleShot,
            Duration::from_millis(100),
            move || {
                let paths = std::mem::take(&mut *files.borrow_mut());
                source_ui::receive(&weak, dest.clone(), paths);
            },
        );
    }
}
