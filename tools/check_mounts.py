"""Reproduce the native view tests with disposable profiles and trusted local fixtures."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import wave
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
SDK = ROOT.parent / "SideB-SDK" / "sdk"


def package(project, output):
    subprocess.run([sys.executable, SDK / "pack.py", project, output], check=True)


def variant(project, target, edit):
    project_copy = target.parent / "variant"
    shutil.copytree(project, project_copy)
    manifest = project_copy / "plugin.json"
    data = json.loads(manifest.read_bytes())
    edit(data)
    manifest.write_text(json.dumps(data, ensure_ascii=False), encoding="utf8")
    package(project_copy, target)


def updated_ui(m):
    m["version"] = "1.0.1"
    del m["appearance"]["navigation"]
    del m["appearance"]["style"]["slots"]["lyrics"]
    home = m["placements"][0]["layout"]
    home.update(heading="音乐空间", order=["recent", "custom"])


def remote_roots(m):
    m["provider"]["vfs"] = {"backend": "remote", "roots": [
        {"key": key, "title": title, "icon": icon}
        for key, title, icon in [
            ("fav", "我喜欢的音乐", "heart"), ("daily", "每日推荐", "star"),
            ("soundtrack", "电影配乐", "list"), ("walk", "城市漫步", "list")
        ]
    ]}


def prepare(home, mode, js):
    if mode == "material":
        return
    worker = home / "Plugins" / "javascript"
    worker.mkdir(parents=True)
    with ZipFile(js) as archive:
        for name in ["plugin.json", "worker.exe"]:
            (worker / name).write_bytes(archive.read(name))
    (home / "test-ui.flag").touch()
    if mode == "native-panel":
        (home / "navigation.flag").touch()
        package(SDK / "native-panel", home / "ui-v1.sbp")
        variant(SDK / "native-panel", home / "ui-v2.sbp", updated_ui)
    elif mode == "mounted-directory":
        package(SDK / "directory", home / "folder.sbp")
        tracks = home / "fixture" / "试听"
        tracks.mkdir(parents=True)
        for title in ["01 · 微光", "02 · 夜色"]:
            with wave.open(str(tracks / (title + ".wav")), "wb") as f:
                f.setparams((1, 2, 48000, 0, "NONE", "not compressed"))
                f.writeframes(bytes(48000 * 2 * 9))
    elif mode == "provider":
        (home / "mock-test.flag").touch()
        (home / "public-audio-test.flag").touch()
        variant(ROOT / "tests/fixtures/provider", home / "remote.sbp", remote_roots)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path, help="Windows binary built with --features view-tests")
    parser.add_argument("--js", type=Path, default=ROOT.parent / "SideB-Essentials/Plugins/javascript.sbp")
    parser.add_argument("--public-audio", action="store_true", help="also play MDN public samples")
    args = parser.parse_args()
    output = ROOT / "out"
    output.mkdir(exist_ok=True)
    suite = Path(tempfile.mkdtemp(prefix="mounts-", dir=output))
    print(suite, flush=True)
    modes = ["native-panel", "mounted-directory", "material"]
    if args.public_audio:
        modes.append("provider")
    for mode in modes:
        home = suite / mode
        home.mkdir()
        prepare(home, mode, args.js)
        env = dict(os.environ, SIDEB_HOME=str(home), SIDEB_PROBE=mode,
                   SIDEB_W="1180", SIDEB_H="758", SIDEB_REQUIRE_LENS="1")
        command = [args.executable.resolve(), "--view-test"]
        if mode in ("native-panel", "material"):
            command.append("--demo")
        result = subprocess.run(command, env=env, timeout=55)
        if result.returncode or not (home / "success").exists():
            raise RuntimeError(f"Probe failed, see {home}")
        print(mode, "OK", flush=True)


if __name__ == "__main__":
    main()
