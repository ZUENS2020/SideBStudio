#[cfg(windows)]
#[path = "../../tools/icon.rs"]
mod icon;
fn main() {
    #[cfg(windows)]
    icon::embed("../../src/icons/app.svg");
}
