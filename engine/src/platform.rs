//! Platform policies shared by the player and optional workers.
use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicU64, Ordering},
};

pub fn app_dir() -> PathBuf {
    env::current_exe()
        .expect("executable location")
        .parent()
        .unwrap()
        .to_owned()
}
pub fn home() -> PathBuf {
    let dir = env::var_os("SIDEB_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            let dir = app_dir();
            dir.join("portable.flag")
                .is_file()
                .then(|| dir.join("Data"))
        })
        .or_else(|| {
            dirs::data_local_dir().map(|d| {
                let old = d.join("SideBStudio");
                let current = d.join("SideB");
                if !current.exists() && old.join("library.sqlite").is_file() {
                    old
                } else {
                    current
                }
            })
        })
        .unwrap_or_else(|| app_dir().join("Data"));
    dir
}

pub fn key(path: &str) -> String {
    if cfg!(windows) {
        path.replace('/', "\\").to_lowercase()
    } else {
        path.to_string()
    }
}

pub fn command(name: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(name);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

pub fn save_json(path: &Path, data: &impl Serialize) -> io::Result<()> {
    use std::io::Write;
    static N: AtomicU64 = AtomicU64::new(0);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let mut f = fs::File::create_new(&tmp)?;
    let result = (|| {
        serde_json::to_writer(&mut f, data)?;
        f.flush()?;
        f.sync_data()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

/// Legacy 0.5 folder settings. Used to import a pre-library profile once.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Playback {
    pub root: String,
    pub track: String,
    pub seconds: f32,
    pub volume: f32,
    pub playing: bool,
}
impl Default for Playback {
    fn default() -> Self {
        Self {
            root: String::new(),
            track: String::new(),
            seconds: 0.,
            volume: 0.35,
            playing: false,
        }
    }
}
impl Playback {
    pub fn read(path: &Path) -> Self {
        let mut p: Self = fs::read(path)
            .ok()
            .and_then(|raw| serde_json::from_slice(&raw).ok())
            .unwrap_or_default();
        p.volume = p.volume.clamp(0., 1.);
        p.seconds = p.seconds.clamp(0., 86_400.);
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filesystem_semantics() {
        assert_eq!(key("A/b") == key(r"a\B"), cfg!(windows));
        assert_eq!(key("A/b") == key("a/b"), cfg!(windows));
    }
}
