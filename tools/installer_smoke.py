"""Exercise the shipping installer only on a fresh GitHub-hosted Windows VM."""
import os
from pathlib import Path
import subprocess
import tempfile
import sqlite3
import time
import tomllib
import winreg
import psutil
import zipfile

KEY = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\SideB_is1"
VERSION = tomllib.loads(Path("Cargo.toml").read_text("utf8"))["workspace"]["package"]["version"]
DIST = Path("dist", VERSION).resolve()
SETUP = DIST / "SideB-Setup-x64.exe"


def registration():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY) as key:
            return {k: winreg.QueryValueEx(key, k)[0] for k in
                    ("InstallLocation", "DisplayVersion", "UninstallString")}
    except FileNotFoundError:
        return {}


def uninstall_exe(info):
    # Inno appends /LOG when UninstallLogging is enabled. We supply our own log.
    prefix, exe, flags = info["UninstallString"].split('"')
    assert not prefix and flags.strip().upper() in ("", "/LOG")
    path = Path(exe)
    assert path.is_file() and path.parent.samefile(info["InstallLocation"])
    return path


def invoke(exe, *args, success=True):
    log = Path(os.environ["RUNNER_TEMP"]) / f"sideb-{time.time_ns()}.log"
    result = subprocess.run([exe, "/SP-", "/VERYSILENT", "/SUPPRESSMSGBOXES",
                             "/NORESTART", f"/LOG={log}", *args], timeout=120)
    if (result.returncode == 0) != success:
        if log.exists():
            print(log.read_text("utf-8-sig", errors="replace")[-3000:])
        raise RuntimeError(f"{exe.name} exit {result.returncode}")
    print(exe.name, args, result.returncode, flush=True)


def main():
    if os.getenv("GITHUB_ACTIONS") != "true" or os.getenv("RUNNER_ENVIRONMENT") != "github-hosted":
        raise SystemExit("Only run on disposable GitHub-hosted Windows runners")
    base = Path(os.environ["LOCALAPPDATA"])
    profile = base / "SideB"
    app = base / "Programs/SideB"
    shortcut = Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs/Side B.lnk"
    assert not any(p.exists() for p in (profile, app, shortcut)) and not registration()
    with tempfile.TemporaryDirectory() as d:
        custom = Path(d) / "测试 目录"
        custom.mkdir()
        marker = custom / "portable.flag"
        marker.touch()
        invoke(SETUP, f"/DIR={custom}", success=False)
        assert marker.exists() and not registration()
        marker.unlink()
        invoke(SETUP, f"/DIR={custom}", "/LANG=zh")
        info = registration()
        assert Path(info["InstallLocation"]) == custom and info["DisplayVersion"] == VERSION
        assert shortcut.is_file() and not profile.exists()
        assert not (custom / "Plugins").exists()
        assert not (custom / "portable.flag").exists()
        assert (custom / "vcruntime140.dll").is_file()
        with zipfile.ZipFile(DIST / "SideB-Windows-x86_64.zip") as z:
            for name in z.namelist():
                if not name.endswith("portable.flag"):
                    assert (custom / Path(name).relative_to("SideB")).read_bytes() == z.read(name)
        # Run the real restart path on the disposable runner, with a separate
        # test profile and no first-run plugin downloads.
        os.environ["SIDEB_HOME"] = str(Path(d) / "test-profile")
        os.environ["SIDEB_CATALOG"] = str(custom / "sideb.catalog.json")
        invoke(SETUP, f"/DIR={custom}", "/SIDEBUPDATE=1", "/SIDEBRESTART=1")
        expected = (custom / "SideB.exe").resolve()
        for _ in range(60):
            restart = next((p for p in psutil.process_iter(["exe", "cmdline"])
                            if p.info["exe"] and Path(p.info["exe"]).name.lower() == "sideb.exe"
                            and Path(p.info["exe"]).resolve() == expected
                            and "--after-update" in (p.info["cmdline"] or [])), None)
            if restart:
                break
            time.sleep(0.25)
        assert restart, "Updated Side B was not launched"
        restart.terminate()
        restart.wait(timeout=15)
        del os.environ["SIDEB_HOME"], os.environ["SIDEB_CATALOG"]
        assert Path(registration()["InstallLocation"]) == custom
        invoke(uninstall_exe(info))
        assert not registration() and not shortcut.exists() and not (custom / "SideB.exe").exists()

    # Simulate the unregistered 0.7.x installation and user-owned files.
    app.mkdir(parents=True)
    player = app / "SideB.exe"
    player.write_bytes(b"old")
    keep = [profile / "library.sqlite", profile / "Plugins/lyrics/disabled",
            profile / "LyricCache/song.lrc", app / "user.txt"]
    for path in keep:
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(b"preserve")
    lock = profile / "instance.lock"
    with lock.open("wb"):
        invoke(SETUP, success=False)
        assert not registration() and player.read_bytes() == b"old"
    invoke(SETUP)
    info = registration()
    assert Path(info["InstallLocation"]) == app
    assert player.read_bytes()[:2] == b"MZ"
    with tempfile.TemporaryDirectory() as d:
        portable = Path(d) / "便携升级"
        portable.mkdir()
        with zipfile.ZipFile(DIST / "SideB-Windows-x86_64.zip") as z:
            z.extractall(portable)
        target = portable / "SideB"
        data = target / "Data"
        data.mkdir()
        db = sqlite3.connect(data / "library.sqlite")
        db.execute("CREATE TABLE kv(k TEXT PRIMARY KEY,v TEXT NOT NULL)")
        db.executemany("INSERT INTO kv VALUES(?,?)", [
            ("tracks", '[{"path":"A.mp3"}]'),
            ("session", '{"queue":[0],"cursor":0,"pos":37,"lists":{"收藏":[0]}}'),
        ])
        db.commit()
        db.close()
        for relative in ("Lyrics/A.lrc", "Plugins/demo/config.json"):
            path = data / relative
            path.parent.mkdir(parents=True)
            path.write_bytes(b"preserve")
        before = {p:p.read_bytes() for p in data.rglob("*") if p.is_file()}
        (target / "SideB.exe").write_bytes(b"unknown")
        invoke(SETUP, f"/DIR={target}", "/SIDEBUPDATE=1", "/SIDEBPORTABLE=1", success=False)
        (target / "SideB.exe").write_bytes(player.read_bytes())
        invoke(SETUP, f"/DIR={target}", "/SIDEBUPDATE=1", "/SIDEBPORTABLE=1")
        assert (target / "SideB.exe").read_bytes() == player.read_bytes()
        assert all(path.read_bytes() == original for path, original in before.items())
        db = sqlite3.connect(data / "library.sqlite")
        assert db.execute("PRAGMA integrity_check").fetchone() == ("ok",)
        assert db.execute("SELECT count(*) FROM kv").fetchone() == (2,)
        db.close()
        assert (target / "portable.flag").exists() and not list(target.glob("unins*.exe"))
        assert registration() == info
    (app / "README.md").unlink()
    invoke(SETUP)
    assert (app / "README.md").is_file()
    uninstaller = uninstall_exe(info)
    with lock.open("rb"):
        invoke(uninstaller, success=False)
        assert player.exists() and registration()
    invoke(uninstaller)
    assert not registration() and not player.exists() and not shortcut.exists()
    assert all(path.read_bytes() == b"preserve" for path in keep)


if __name__ == "__main__":
    main()
