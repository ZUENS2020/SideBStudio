//! Install only the player, documentation and trusted plugin catalog.
use std::{fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let test = std::env::args_os().nth(1);
    let root = test.clone().map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Programs/SideB")
    });
    fs::create_dir_all(&root)?;
    let files: &[(&str, &[u8])] = include!("../out/payload.rs");
    for &(name, data) in files {
        let path = root.join(name);
        let tmp = root.join(format!(".{}.{}.tmp", name, std::process::id()));
        fs::write(&tmp, data)?;
        if path.is_file() && (name == "SideB.exe" || name == "sideb.catalog.json") {
            fs::copy(&path, root.join(format!("{name}.previous")))?;
        }
        if let Err(e) = fs::rename(&tmp, &path) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
    }
    if test.is_none() {
        let programs = PathBuf::from(std::env::var_os("APPDATA").unwrap())
            .join("Microsoft/Windows/Start Menu/Programs");
        fs::create_dir_all(&programs)?;
        fs::write(
            programs.join("Side B Player.cmd"),
            "@start \"\" \"%LOCALAPPDATA%\\Programs\\SideB\\SideB.exe\"\r\n",
        )?;
    }
    println!("Installed Side B in {}", root.display());
    Ok(())
}
