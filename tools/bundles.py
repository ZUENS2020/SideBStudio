"""Build optional .sbp packages and a separate, offline release catalog."""

import argparse
import hashlib
import json
import platform
import shutil
import stat
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
NATIVE = {
    "studio": "side-b-studio",
    "ncm": "sideb-ncm",
    "converter": "sideb-converter",
    "lyrics": "sideb-lyrics",
    "cloudmusic": "sideb-cloudmusic",
    "translation": "sideb-translation",
    "javascript": "sideb-javascript",
}


def host_target():
    os_name = {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}[
        platform.system()
    ]
    arch = {"amd64": "x86_64", "arm64": "aarch64"}.get(
        platform.machine().lower(), platform.machine().lower()
    )
    return f"{os_name}-{arch}"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def entry(z, name, data):
    info = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
    info.external_attr = (stat.S_IFREG | 0o644) << 16
    z.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=5)


def packages(release, root, target, sandbox=True):
    win = target.startswith("windows-")
    suffix = ".exe" if win else ""
    worker = "worker" + suffix
    out = root / "Plugins"
    out.mkdir(parents=True, exist_ok=True)
    catalog = []
    files = []

    def add(folder, data):
        manifest = json.loads(
            (HERE / folder / "plugin.json").read_text(encoding="utf-8")
        )
        if data:
            manifest.update(
                platforms=[target],
                files={name: sha(file.read_bytes()) for name, file in data.items()},
            )
        raw = json.dumps(
            manifest, sort_keys=True, ensure_ascii=False, separators=(",", ":")
        ).encode()
        if data:
            catalog.append(sha(raw))
        path = out / (manifest["id"] + ".sbp")
        with zipfile.ZipFile(path, "w") as z:
            entry(z, "plugin.json", raw)
            for name, file in sorted(data.items()):
                entry(z, name, file.read_bytes())
        with zipfile.ZipFile(path) as z:
            assert not z.testzip()
        files.append(path)

    for addon, binary in NATIVE.items():
        add("plugins/" + addon, {worker: release / (binary + suffix)})
    if target == "windows-x86_64" and sandbox:
        helper = release / "side-b-worker.exe"
        scripts = {worker: helper}
        for name in [
            "python.exe",
            "python314.dll",
            "vcruntime140.dll",
            "vcruntime140_1.dll",
            "python314.zip",
            "python314._pth",
            "LICENSE.txt",
        ]:
            scripts["python/" + name] = release / "python" / name
        for p in (HERE / "sdk/scripts").iterdir():
            if p.suffix in (".py", ".js"):
                scripts["scripts/" + p.name] = p
        add("sandbox/scripts", scripts)
        add(
            "sandbox/effects",
            {worker: helper, "side-b-fx.exe": release / "side-b-fx.exe"},
        )
    import sys

    sys.path.insert(0, str(HERE / "sdk"))
    from pack import package

    for project in ("sidecar", "artist", "lined"):
        folder = HERE / "sdk" / project
        meta = json.loads((folder / "plugin.json").read_text(encoding="utf-8"))
        files.append(package(folder, out / (meta["id"] + ".sbp")))
    (root / "sideb.catalog.json").write_text(
        json.dumps(sorted(catalog)) + "\n", encoding="utf-8"
    )
    return files


def stage(release, root, target, sandbox=True):
    files = packages(release, root, target, sandbox)
    suffix = ".exe" if target.startswith("windows-") else ""
    exe = root / ("SideB" + suffix)
    shutil.copy2(release / ("side-b" + suffix), exe)
    exe.chmod(0o755)
    return exe, files


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", type=Path, default=HERE / "target/release")
    parser.add_argument("--stage", type=Path, default=HERE / "out/dev")
    parser.add_argument("--target", default=host_target())
    parser.add_argument("--without-sandbox", action="store_true")
    args = parser.parse_args()
    exe, files = stage(args.bin, args.stage, args.target, not args.without_sandbox)
    print(f"{args.target}: {exe} + {len(files)} separate packages")
