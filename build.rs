#[cfg(any(windows, target_os = "macos"))]
#[path = "tools/icon.rs"]
mod icon;
fn main() {
    #[cfg(any(windows, target_os = "macos"))]
    icon::embed("src/icons/app.svg");
}
