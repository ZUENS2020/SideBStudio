//! Per-user installer. The bootstrap must run on PCs without MSVC installed.
#![windows_subsystem = "windows"]
use std::{env, fs, io, path::PathBuf, process::Command};
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
}
fn message(text: &str, kind: u32) -> i32 {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide("Side B");
    let body = wide(text);
    unsafe { MessageBoxW(0, body.as_ptr(), title.as_ptr(), kind) }
}
fn local(name: &str) -> io::Result<PathBuf> {
    env::var_os(name)
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other(name.to_owned()))
}
// Stage the link with the rest of the installation for rollback.
fn shortcut(root: &std::path::Path) -> io::Result<Vec<u8>> {
    use std::os::windows::process::CommandExt;
    let script = r#"
$ErrorActionPreference='Stop'
$path=Join-Path ([IO.Path]::GetTempPath()) (([Guid]::NewGuid().ToString())+'.lnk')
try {
    $link=(New-Object -ComObject WScript.Shell).CreateShortcut($path)
    $link.TargetPath=$env:SIDEB_SETUP_EXE
    $link.WorkingDirectory=[IO.Path]::GetDirectoryName($link.TargetPath)
    $link.IconLocation=$link.TargetPath+',0'
    $link.Description='Side B'
    $link.Save()
    $bytes=[IO.File]::ReadAllBytes($path)
    [Console]::OpenStandardOutput().Write($bytes,0,$bytes.Length)
} finally {Remove-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue}
"#;
    let output =
        Command::new(local("SystemRoot")?.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("SIDEB_SETUP_EXE", root.join("SideB.exe"))
            .creation_flags(0x08000000)
            .output()?;
    if !output.status.success() || !output.stdout.starts_with(&[76, 0, 0, 0]) {
        return Err(io::Error::other("无法创建 Side B 快捷方式"));
    }
    Ok(output.stdout)
}

fn install(test: Option<PathBuf>) -> io::Result<PathBuf> {
    let root = match &test {
        Some(dir) => dir.clone(),
        None => local("LOCALAPPDATA")?.join("Programs/SideB"),
    };
    let data = match &test {
        Some(dir) => dir.join("Data"),
        None => {
            let base = local("LOCALAPPDATA")?;
            let old = base.join("SideBStudio");
            let current = base.join("SideB");
            if !current.exists() && old.join("library.sqlite").is_file() {
                old
            } else {
                current
            }
        }
    };
    fs::create_dir_all(&root)?;
    fs::create_dir_all(&data)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data.join("instance.lock"))?;
    lock.try_lock()
        .map_err(|_| io::Error::other("请先从托盘退出 Side B，再重新运行安装程序。"))?;
    let files: &[(&str, &[u8])] = include!("../out/payload.rs");
    let mut plan: Vec<_> = files
        .iter()
        .map(|&(name, bytes)| {
            if let Some(rel) = name.strip_prefix("Data/") {
                (data.join(rel), bytes)
            } else {
                (root.join(name), bytes)
            }
        })
        .collect();
    let link;
    if test.is_none() {
        let programs = local("APPDATA")?.join("Microsoft/Windows/Start Menu/Programs");
        link = shortcut(&root)?;
        plan.push((programs.join("Side B.lnk"), link.as_slice()));
    }
    // Keep user-owned files (library, translations, disabled markers and
    // grants) outside the replacement set. Grants are bound to manifest hashes.
    let mut saved: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
    let result = (|| -> io::Result<()> {
        for (i, (path, bytes)) in plan.iter().enumerate() {
            let parent = path.parent().unwrap();
            fs::create_dir_all(parent)?;
            if !parent
                .canonicalize()?
                .starts_with(if path.starts_with(&data) {
                    data.canonicalize()?
                } else if path.starts_with(&root) {
                    root.canonicalize()?
                } else {
                    parent.canonicalize()?
                })
            {
                return Err(io::Error::other("安装路径包含外部链接"));
            }
            let temp = parent.join(format!(".sideb-{}-{i}.tmp", std::process::id()));
            let old = parent.join(format!(".sideb-{}-{i}.old", std::process::id()));
            let mut f = fs::File::create_new(&temp)?;
            use std::io::Write;
            let stage = f.write_all(bytes);
            drop(f);
            let op = (|| -> io::Result<()> {
                stage?;
                let backup = if path.try_exists()? {
                    if !path.symlink_metadata()?.file_type().is_file() || old.try_exists()? {
                        return Err(io::Error::other("文件冲突，请检查安装目录"));
                    }
                    fs::rename(path, &old)?;
                    Some(old)
                } else {
                    None
                };
                saved.push((path.clone(), backup));
                fs::rename(&temp, path)
            })();
            if let Err(e) = op {
                let _ = fs::remove_file(temp);
                return Err(io::Error::other(format!("{} · {e}", path.display())));
            }
        }
        Ok(())
    })();
    if let Err(e) = result {
        for (path, old) in saved.into_iter().rev() {
            if let Some(previous) = old {
                let _ = fs::rename(previous, path);
            } else {
                let _ = fs::remove_file(path);
            }
        }
        return Err(e);
    }
    for (path, old) in saved {
        if let Some(previous) = old {
            if path == root.join("SideB.exe") || path == root.join("sideb.catalog.json") {
                let _ = fs::rename(previous, path.with_added_extension("previous"));
            } else {
                let _ = fs::remove_file(previous);
            }
        }
    }
    if test.is_none() {
        let programs = local("APPDATA")?.join("Microsoft/Windows/Start Menu/Programs");
        for name in ["Side B.cmd", "Side B Player.cmd"] {
            let path = programs.join(name);
            if fs::read(&path).is_ok_and(|s| {
                s == b"@start \" \" \"%LOCALAPPDATA%\\Programs\\SideB\\SideB.exe\"\r\n"
            }) {
                let _ = fs::remove_file(path);
            }
        }
    }
    Ok(root)
}
fn main() {
    let arg = env::args_os().nth(1);
    let quiet = arg.as_deref() == Some(std::ffi::OsStr::new("--quiet"));
    let dir = arg.filter(|_| !quiet).map(PathBuf::from);
    let interactive = dir.is_none() && !quiet;
    let result=install(dir).and_then(|root|{
        if interactive && message("安装完成。已安装运行库和基础插件。\n在线歌词需在设置中授权 lrclib.net。\n\n现在打开 Side B 吗？",0x44)==6{
            Command::new(root.join("SideB.exe")).current_dir(root).spawn()?;
        }
        Ok(())
    });
    if let Err(e) = result {
        if interactive {
            message(&format!("安装未完成\n{e}"), 0x10);
        }
        std::process::exit(1)
    }
}
