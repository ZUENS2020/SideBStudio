//! A copy outside the installation owns the installer, health check and restart.
use super::*;
use std::{env, path::Path, thread::sleep, time::Duration};

const PROGRAM: &[&str] = &[
    "SideB.exe",
    "sideb.catalog.json",
    "libEGL.dll",
    "libGLESv2.dll",
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "msvcp140.dll",
    "NOTICE.txt",
    "README.md",
    "LICENSES.chromium.html",
    "LICENSE.electron.txt",
];

#[derive(serde::Serialize, serde::Deserialize)]
struct Request {
    dir: PathBuf,
    meta: Update,
    signature: Vec<u8>,
    resume: Option<String>,
}

fn root() -> PathBuf {
    platform::home().join("Updates")
}
fn log(message: impl std::fmt::Display) {
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root().join("update.log"))
    {
        let _ = writeln!(f, "{:?} {message}", std::time::SystemTime::now());
    }
}

pub fn can_start() -> bool {
    let dir = platform::app_dir();
    for file in [".sideb-install.lock", ".sideb-handoff.lock"] {
        if file == ".sideb-handoff.lock" && env::var_os("SIDEB_HEALTH").is_some() {
            continue;
        }
        let path = dir.join(file);
        if path.exists()
            && fs::File::open(path)
                .and_then(|f| f.try_lock().map_err(Into::into))
                .is_err()
        {
            return false;
        }
    }
    true
}

pub(super) fn launch(ready: &Ready) -> media::Result<()> {
    let resume = APP.with_borrow_mut(|a| -> media::Result<_> {
        if a.files.copying.is_some() {
            return Err("请等待文件复制完成".into());
        }
        let d = &mut a.d;
        d.s.pos = d.playback_time();
        d.write("session", &d.s)?;
        Ok(d.current()
            .filter(|_| d.playing())
            .map(|i| d.tracks[i].path.clone()))
    })?;
    let dir = platform::app_dir();
    let temp = tempfile::Builder::new()
        .prefix("handoff-")
        .tempdir_in(root())?;
    let helper = temp.path().join("helper.exe");
    fs::copy(env::current_exe()?, &helper)?;
    for name in ["vcruntime140.dll", "vcruntime140_1.dll", "msvcp140.dll"] {
        if dir.join(name).is_file() {
            fs::copy(dir.join(name), temp.path().join(name))?;
        }
    }
    let mut child = platform::command(&helper)
        .arg("--supervise-update")
        .current_dir(temp.path())
        .env("SIDEB_HOME", platform::home())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let data = Request {
        dir,
        meta: ready.meta.clone(),
        signature: ready.signature.clone(),
        resume,
    };
    serde_json::to_writer(child.stdin.take().unwrap(), &data)?;
    // Only exit when the helper owns its own verified read handle and backup.
    let mut pipe = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut ack = [0];
        let _ = tx.send(pipe.read_exact(&mut ack).is_ok() && ack == [1]);
    });
    if !matches!(rx.recv_timeout(Duration::from_secs(30)), Ok(true)) {
        let _ = child.kill();
        let _ = child.wait();
        return Err("更新准备失败，详见 Updates/update.log".into());
    }
    let _ = temp.keep();
    slint::quit_event_loop()?;
    Ok(())
}

fn copy_program(from: &Path, to: &Path) -> media::Result<()> {
    for name in PROGRAM {
        let source = from.join(name);
        if source.is_file() {
            let target = to.join(name);
            if target.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
                return Err("拒绝覆盖链接".into());
            }
            if target.is_file() && hash(&source)? == hash(&target)? {
                continue;
            }
            let mut temp = tempfile::NamedTempFile::new_in(to)?;
            std::io::copy(&mut fs::File::open(source)?, &mut temp)?;
            temp.as_file().sync_all()?;
            temp.persist(target)?;
        }
    }
    Ok(())
}

pub fn supervise() -> media::Result<()> {
    let result = run();
    if let Err(e) = &result {
        log(format!("handoff failed: {e}"))
    }
    result
}

fn hash(path: &Path) -> std::io::Result<[u8; 32]> {
    let mut digest = Sha256::new();
    std::io::copy(&mut fs::File::open(path)?, &mut digest)?;
    Ok(digest.finalize().into())
}

fn run() -> media::Result<()> {
    let req: Request = serde_json::from_reader(std::io::stdin().take(65536))?;
    req.meta.verify(PUBLIC_KEY, &req.signature)?;
    if version(req.meta.tag.strip_prefix('v').unwrap_or("")) <= version(VERSION) {
        return Err("版本无效".into());
    }
    let ready = locked(cache(), &req.meta, req.signature)?;
    let dir = &req.dir;
    let exe = dir.join("SideB.exe");
    let gate = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(".sideb-handoff.lock"))?;
    gate.try_lock()?;
    let backup = platform::app_dir().join("backup");
    fs::create_dir(&backup)?;
    copy_program(dir, &backup)?;
    if hash(&backup.join("SideB.exe"))? != hash(&env::current_exe()?)? {
        return Err("安装目录不匹配".into());
    }
    std::io::stdout().write_all(&[1])?;
    std::io::stdout().flush()?;
    let instance = fs::File::open(platform::home().join("instance.lock"))?;
    for attempt in 0..200 {
        if instance.try_lock().is_ok() {
            break;
        }
        if attempt == 199 {
            return Err("等待播放器退出超时".into());
        }
        sleep(Duration::from_millis(100));
    }
    instance.unlock()?;
    drop(instance);
    let mut setup = platform::command(&ready.path);
    setup
        .current_dir(dir)
        .args([
            "/SILENT",
            "/SP-",
            "/NORESTART",
            "/SIDEBUPDATE=1",
            "/SUPPRESSMSGBOXES",
        ])
        .arg(format!("/DIR={}", dir.display()));
    if dir.join("portable.flag").is_file() {
        setup.arg("/SIDEBPORTABLE=1");
    }
    let health = platform::app_dir().join("ready");
    let mut player = platform::command(&exe);
    player
        .current_dir(dir)
        .arg("--after-update")
        .env_remove("SIDEB_UPDATE_FAILED")
        .env_remove("SIDEB_RESUME_TRACK");
    if let Some(track) = req.resume {
        player
            .env("SIDEB_RESUME_TRACK", track)
            .arg("--resume-after-update");
    }
    let status = setup.status();
    log(format!("setup: {status:?}"));
    if status.is_ok_and(|s| s.success()) {
        player.env("SIDEB_HEALTH", &health);
        match player.spawn() {
            Ok(mut child) => {
                for _ in 0..450 {
                    if child.try_wait()?.is_some() {
                        break;
                    }
                    if fs::read_to_string(&health).is_ok_and(|tag| tag == req.meta.tag) {
                        log("new player ready");
                        return Ok(());
                    }
                    sleep(Duration::from_millis(100));
                }
                if child.try_wait()?.is_none() {
                    log("player still running without acknowledgement, retained backup");
                    return Ok(());
                }
                log("player exited before ready");
            }
            Err(e) => log(format!("restart failed: {e}")),
        }
    }
    // Inno normally undoes failed installs. Recover missing or changed
    // program files as well, without ever restoring the user's Data folder.
    copy_program(&backup, dir)?;
    log("restored program files");
    drop(gate);
    player
        .env_remove("SIDEB_HEALTH")
        .env("SIDEB_UPDATE_FAILED", "1")
        .spawn()?;
    Ok(())
}

pub fn signal_ready() {
    if let Some(path) = env::var_os("SIDEB_HEALTH") {
        let path = PathBuf::from(path);
        if path.file_name().is_some_and(|v| v == "ready")
            && path.parent().and_then(Path::parent) == Some(root().as_path())
        {
            slint::Timer::single_shot(Duration::from_millis(900), move || {
                let _ = fs::write(path, format!("v{VERSION}"));
            });
        }
    }
}

pub fn cleanup() {
    for attempt in 0..3 {
        match fs::remove_file(cache()) {
            Ok(()) => break,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) => {
                log(format!("cache cleanup {attempt}: {e}"));
                sleep(Duration::from_secs(2));
            }
        }
    }
    if let Some(health) = env::var_os("SIDEB_HEALTH") {
        let marker = PathBuf::from(health);
        if let Some(dir) = marker.parent()
            && dir.parent() == Some(root().as_path())
            && dir
                .file_name()
                .is_some_and(|v| v.to_string_lossy().starts_with("handoff-"))
            && fs::read_to_string(&marker).is_ok_and(|tag| tag == format!("v{VERSION}"))
        {
            for name in PROGRAM {
                let _ = fs::remove_file(dir.join("backup").join(name));
            }
            let _ = fs::remove_dir(dir.join("backup"));
            for name in [
                "helper.exe",
                "ready",
                "vcruntime140.dll",
                "vcruntime140_1.dll",
                "msvcp140.dll",
            ] {
                let _ = fs::remove_file(dir.join(name));
            }
            if let Err(e) = fs::remove_dir(dir) {
                log(format!("staging cleanup: {e}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rollback_preserves_portable_profile() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path();
        let backup = app.join("backup");
        fs::create_dir(&backup).unwrap();
        fs::create_dir(app.join("Data")).unwrap();
        fs::write(app.join("SideB.exe"), b"old").unwrap();
        copy_program(app, &backup).unwrap();
        fs::write(app.join("SideB.exe"), b"new").unwrap();
        fs::write(app.join("Data/library.sqlite"), b"updated session").unwrap();
        copy_program(&backup, app).unwrap();
        assert_eq!(fs::read(app.join("SideB.exe")).unwrap(), b"old");
        assert_eq!(
            fs::read(app.join("Data/library.sqlite")).unwrap(),
            b"updated session"
        );
    }
}
