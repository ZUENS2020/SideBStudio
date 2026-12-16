"""Build optional .sbp packages and a separate, offline release catalog."""

import argparse
import subprocess
import json
import platform
import shutil
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parents[1]
def host_target():
    os_name = {"Darwin": "macos", "Linux": "linux", "Windows": "windows"}[
        platform.system()
    ]
    arch = {"amd64": "x86_64", "arm64": "aarch64"}.get(
        platform.machine().lower(), platform.machine().lower()
    )
    return f"{os_name}-{arch}"


def sdk_root():
    host = subprocess.check_output(["rustc", "-vV"], text=True).split("host: ")[1].splitlines()[0]
    meta = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", host,
    ]))
    api = next(p for p in meta["packages"] if p["name"] == "lyric-api")
    return Path(api["manifest_path"]).parents[2]


def packages(release, root, target, sandbox=True):
    from essentials import BASIC, CACHE, fetch, materialize, sha

    lock = json.loads((HERE / "tools/official.lock.json").read_bytes())
    out = root / "Plugins"
    out.mkdir(parents=True, exist_ok=True)
    CACHE.mkdir(parents=True, exist_ok=True)
    files = []
    for name, pin in lock["targets"][target].items():
        if name in BASIC or (name == "effects" and not sandbox):
            continue
        digest = pin["sha256"]
        cached = CACHE / (digest + ".sbp")
        if not cached.exists():
            data = fetch(f"SideB-Official-Plugins/{lock['commit']}/releases/{lock['source']}/{pin['path']}", digest)
            cached.write_bytes(data)
        if sha(cached.read_bytes()) != digest:
            raise ValueError("Invalid cached package " + name)
        with zipfile.ZipFile(cached) as z:
            m = json.loads(z.read("plugin.json"))
            if m["id"] != name or ("worker.exe" in m["files"] and
                    (not m.get("signature") or m["source_commit"] != lock["source"] or m["platforms"] != [target])):
                raise ValueError("Invalid pinned manifest " + name)
        files.append(Path(shutil.copyfile(cached, out / (name + ".sbp"))))
    materialize(target, root, files)
    return files + [out / (name + ".sbp") for name in BASIC]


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
