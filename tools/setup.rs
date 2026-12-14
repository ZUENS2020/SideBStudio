//! Standalone, per-user installer. Compile after building the Slint target.
use std::{fs, io, path::PathBuf};
fn main() -> io::Result<()> {
    let test = std::env::args_os().nth(1);
    let root = test.clone().map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Programs/SideBStudio")
    });
    fs::create_dir_all(&root)?;
    let exe = root.join("SideB.exe");
    let temp = root.join("SideB.new");
    fs::write(&temp, include_bytes!("../target/release/side-b.exe"))?;
    if exe.exists() {
        fs::copy(&exe, root.join("SideB.previous"))?;
    }
    fs::rename(&temp, &exe)?;
    fs::write(root.join("README.md"), include_bytes!("../README.md"))?;
    fs::write(root.join("NOTICE.txt"), include_bytes!("../out/NOTICE.txt"))?;
    let files: &[(&str, &[u8])] = include!("../out/payload.rs");
    for (name, data) in files {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, data)?;
    }
    fs::create_dir_all(root.join("effects"))?;
    if test.is_none() {
        let programs = PathBuf::from(std::env::var_os("APPDATA").unwrap())
            .join("Microsoft/Windows/Start Menu/Programs");
        fs::write(
            programs.join("SIDE B.cmd"),
            "@start \"\" \"%LOCALAPPDATA%\\Programs\\SideBStudio\\SideB.exe\"\r\n",
        )?;
    }
    println!("Installed SIDE B in {}", root.display());
    Ok(())
}
