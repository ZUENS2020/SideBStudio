"""Reproducible file allowlists. Never archive a portable user's Data directory."""

import argparse
import hashlib
import json
import os
import plistlib
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path

from bundles import HERE, NATIVE, host_target, stage
from verify_release import require_shipping_player

OUT = HERE / "out"
VERSION = tomllib.loads((HERE / "Cargo.toml").read_text(encoding="utf8"))["workspace"][
    "package"
]["version"]


def notices():
    registry = (
        Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
    )
    if not registry.is_dir():
        raise FileNotFoundError("Set CARGO_HOME to the registry used for this build")
    roots = sorted(p for p in registry.iterdir() if p.is_dir())
    seen = {}
    path = OUT / "NOTICE.txt"
    with path.open("w", encoding="utf8", newline="\n") as f:
        print(
            "Side B | Rust lock inventory, including optional and development packages",
            file=f,
        )
        print(
            "Repeated license texts are referenced by the first package that contains them.",
            file=f,
        )
        for dep in tomllib.loads((HERE / "Cargo.lock").read_text(encoding="utf8"))[
            "package"
        ]:
            name = dep["name"] + "-" + dep["version"]
            if dep.get("source", "").startswith("registry+"):
                source = next(
                    (r / name for r in roots if (r / name / "Cargo.toml").is_file()),
                    None,
                )
            elif dep["name"] == "i-slint-renderer-skia":
                source = HERE / "vendor" / dep["name"]
                print("\nLocal changes to the Skia renderer", file=f)
                print((source / "SIDE-B.md").read_text(encoding="utf8"), file=f)
            else:
                continue
            if not source:
                print("\n---", name, "(not in the local build registry)", file=f)
                continue
            pkg = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf8"))[
                "package"
            ]
            print(
                "\n---", name, pkg.get("license", ""), pkg.get("repository", ""), file=f
            )
            files = {
                p
                for p in source.iterdir()
                if p.name.upper().startswith(
                    ("LICENSE", "COPYING", "NOTICE", "LICENCE")
                )
            }
            folder = source / "LICENSES"
            if folder.is_dir():
                files.update(folder.glob("*"))
            if pkg.get("license-file"):
                extra = source / pkg["license-file"]
                if extra.resolve().is_relative_to(source.resolve()):
                    files.add(extra)
            for item in sorted(files):
                if not item.is_file() or item.is_symlink():
                    continue
                data = item.read_text(encoding="utf8", errors="replace")
                digest = hashlib.sha256(data.encode()).digest()
                label = f"{name}/{item.relative_to(source).as_posix()}"
                if digest in seen:
                    print(label, "see", seen[digest], file=f)
                else:
                    print(label, data, sep="\n", file=f)
                    seen[digest] = label
    if not seen:
        raise ValueError("Cargo registry was empty")
    return path


def archive(path, payload):
    if path.suffix == ".gz":
        with tarfile.open(path, "w:gz", compresslevel=6) as z:
            for name, file in sorted(payload.items()):
                info = z.gettarinfo(str(file), arcname=name)
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                info.mode = 0o755 if name.endswith("/SideB") else 0o644
                with file.open("rb") as f:
                    z.addfile(info, f)
        with tarfile.open(path, "r:gz") as z:
            assert set(z.getnames()) == set(payload)
            for member in z.getmembers():
                assert (
                    member.isfile()
                    and z.extractfile(member).read()
                    == payload[member.name].read_bytes()
                )
                if member.name.endswith("/SideB"):
                    assert member.mode == 0o755
    else:
        with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as z:
            for name, file in sorted(payload.items()):
                z.write(
                    file,
                    name,
                    compress_type=zipfile.ZIP_STORED
                    if name.endswith(".sbp")
                    else zipfile.ZIP_DEFLATED,
                )
        with zipfile.ZipFile(path) as z:
            assert not z.testzip() and set(z.namelist()) == set(payload)
    print("Verified", path.name, len(payload), "files", flush=True)


def setup(dist, files):
    entries = [
        f'({json.dumps(rel)},include_bytes!(r"{src.absolute()}") as &[u8])'
        for rel, src in files.items()
    ]
    (OUT / "payload.rs").write_text(
        "&[\n" + ",\n".join(entries) + "\n]", encoding="utf8"
    )
    setup = dist / "SideB-Setup-x64.exe"
    subprocess.run(
        [
            "rustc",
            "--edition=2024",
            "-C",
            "strip=symbols",
            "-O",
            "tools/setup.rs",
            "-o",
            str(OUT / setup.name),
        ],
        check=True,
    )
    shutil.copy2(OUT / setup.name, setup)
    with tempfile.TemporaryDirectory(dir=OUT) as tmp:
        install = Path(tmp) / "安装测试"
        subprocess.run([setup, install], check=True)
        assert {p.name for p in install.iterdir()} == set(files)
        for rel, src in files.items():
            assert (install / rel).read_bytes() == src.read_bytes()
        subprocess.run([setup, install], check=True)
        assert (install / "SideB.exe.previous").read_bytes() == files[
            "SideB.exe"
        ].read_bytes()


def checksum(dist):
    files = [
        p for p in dist.iterdir() if p.is_file() and p.suffix in (".exe", ".zip", ".gz")
    ]
    with (dist / "SHA256SUMS.txt").open("w", encoding="ascii", newline="\n") as f:
        for p in sorted(files):
            print(hashlib.sha256(p.read_bytes()).hexdigest() + "  " + p.name, file=f)


def sign(path):
    subprocess.run(
        ["codesign", "--force", "--sign", "-", "--timestamp=none", str(path)],
        check=True,
    )


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("--bin", type=Path, default=HERE / "target/release")
    cli.add_argument(
        "--target",
        default=host_target(),
        choices=[
            "windows-x86_64",
            "linux-x86_64",
            "linux-aarch64",
            "macos-x86_64",
            "macos-aarch64",
        ],
    )
    cli.add_argument("--dist", type=Path, default=HERE / "dist" / VERSION)
    cli.add_argument("--without-sandbox", action="store_true")
    cli.add_argument(
        "--source", action="store_true", help="Include a git archive of HEAD"
    )
    args = cli.parse_args()
    dist = args.dist.resolve()
    dist.mkdir(parents=True, exist_ok=True)
    OUT.mkdir(exist_ok=True)
    os_name, arch = args.target.split("-")
    label = {"windows": "Windows", "linux": "Linux", "macos": "macOS"}[os_name]
    group = label + ("-" + arch if os_name == "macos" or arch != "x86_64" else "")
    prefix = f"SideB-{label}-{arch}"
    dest = dist / group
    dest.mkdir(exist_ok=True)
    name = "SideB.exe" if os_name == "windows" else "SideB"
    if os_name in ("windows", "macos") and host_target() != args.target:
        raise ValueError("Build with native platform tools")
    with tempfile.TemporaryDirectory(dir=OUT) as tmp:
        tmp = Path(tmp)
        release = args.bin.resolve()
        if os_name == "macos":
            # Sign workers before computing the pinned hash. Never modify the original binary.
            signed = tmp / "signed"
            signed.mkdir()
            for binary in ["side-b", *NATIVE.values()]:
                shutil.copy2(release / binary, signed / binary)
                sign(signed / binary)
            release = signed
        exe, addons = stage(release, tmp, args.target, not args.without_sandbox)
        require_shipping_player(exe.read_bytes())
        guide = tmp / "README.md"
        guide.write_text(
            (HERE / "README.md")
            .read_text(encoding="utf8")
            .replace("[SDK](sdk/README.md)", "SideB-SDK.zip 内的 sdk/README.md")
            .replace("[构建与验证](docs/TESTS.md)", "源码包中的 docs/TESTS.md")
            .replace("[设计记录](docs/PLAN.md)", "源码包中的 docs/PLAN.md")
            .replace("[材质与对照图](docs/GLASS.md)", "源码包中的 docs/GLASS.md"),
            encoding="utf8",
        )
        files = {
            name: exe,
            "sideb.catalog.json": tmp / "sideb.catalog.json",
            "README.md": guide,
            "NOTICE.txt": notices(),
        }
        assert all(p.is_file() for p in files.values())
        addon_files = {"Plugins/" + p.name: p for p in addons}
        if os_name == "windows":
            setup(dist, files)
            (tmp / "portable.flag").touch()
            files["portable.flag"] = tmp / "portable.flag"
        if os_name == "macos":
            app = tmp / "Side B.app"
            mac = app / "Contents/MacOS"
            mac.mkdir(parents=True)
            shutil.copy2(exe, mac / name)
            resources = app / "Contents/Resources"
            resources.mkdir()
            shutil.copy2(files["sideb.catalog.json"], resources / "sideb.catalog.json")
            meta = {
                "CFBundleExecutable": name,
                "CFBundleIdentifier": "local.sideb.player",
                "CFBundleName": "Side B",
                "CFBundlePackageType": "APPL",
                "CFBundleShortVersionString": VERSION,
                "CFBundleVersion": VERSION,
                "NSHighResolutionCapable": True,
            }
            (app / "Contents/Info.plist").write_bytes(plistlib.dumps(meta))
            sign(app)
            subprocess.run(["codesign", "--verify", "--strict", app], check=True)
            files = {
                key: v for key, v in files.items() if key in ("NOTICE.txt", "README.md")
            }
            files.update(
                {
                    p.relative_to(tmp).as_posix(): p
                    for p in app.rglob("*")
                    if p.is_file()
                }
            )
        for key, src in {**files, **addon_files}.items():
            out = dest / key
            out.parent.mkdir(parents=True, exist_ok=True)
            if not out.is_file() or out.read_bytes() != src.read_bytes():
                shutil.copy2(src, out)
            assert src.read_bytes() == out.read_bytes()
        archive(
            dist / (prefix + (".tar.gz" if os_name == "linux" else ".zip")),
            {"SideB/" + key: v for key, v in files.items()},
        )
        archive(
            dist / (prefix + "-Plugins.zip"),
            {
                **addon_files,
                "README.md": guide,
                "NOTICE.txt": files["NOTICE.txt"],
            },
        )
    sdk = {
        p.relative_to(HERE).as_posix(): p
        for p in (HERE / "sdk").rglob("*")
        if p.is_file()
        and not p.is_symlink()
        and "__pycache__" not in p.parts
        and p.suffix in (".py", ".js", ".json", ".md")
    }
    archive(dist / "SideB-SDK.zip", sdk)
    if args.source:
        name = dist / "SideB-Source.zip"
        subprocess.run(
            [
                "git",
                "archive",
                "--format=zip",
                "--prefix=SideB/",
                "-o",
                str(name),
                "HEAD",
            ],
            check=True,
        )
        with zipfile.ZipFile(name) as z:
            assert not z.testzip()
    checksum(dist)
    print(args.target, VERSION, "verified at", dest, flush=True)


if __name__ == "__main__":
    main()
