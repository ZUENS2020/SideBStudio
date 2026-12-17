"""Validate distributed archives in place without extracting or running them."""

import argparse
import hashlib
import io
import json
import tarfile
import tomllib
import zipfile
from pathlib import Path, PurePosixPath


from essentials import BASIC


def digest(data):
    return hashlib.sha256(data).hexdigest()


def clean(name):
    p = PurePosixPath(name)
    assert not p.is_absolute() and ".." not in p.parts and "\\" not in name
    assert not set(p.parts).intersection(
        {"Data", "__pycache__", ".git", "target", "out", "reference", ".cargo-cache"}
    )
    assert p.suffix.lower() not in {
        ".ncm",
        ".mp3",
        ".ogg",
        ".wav",
        ".flac",
        ".m4a",
        ".sqlite",
        ".mp4",
    }
    assert p.name not in {
        "library.sqlite",
        "player.json",
        "frontend.json",
        "grants.json",
    }


def require_shipping_player(data):
    """Fail packaging even if an instrumented EXE was copied in by mistake."""
    for flag in (
        "SIDEB_DESKTOP_METER",
        "SIDEB_TEST_FULLSCREEN",
        "SIDEB_QA_PHASE_US",
        "SIDEB_QA_TIMER",
        "SIDEB_QA_LONG",
        "SIDEB_GPU_PREVIEW",
        "SIDEB_VERIFY_FLOW",
        "--view-test",
    ):
        if any(flag.encode(enc) in data for enc in ("ascii", "utf-16-le")):
            raise ValueError(
                f"Refusing to release a diagnostic player ({flag}). Rebuild without view-tests or flow-validation."
            )


def core(archive, prefix="SideB-"):
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as z:
            assert z.testzip() is None
            files = {f: z.read(f) for f in z.namelist()}
            assert len(files) == len(z.infolist())
    else:
        with tarfile.open(archive) as tar:
            files = {f.name: tar.extractfile(f).read() for f in tar if f.isfile()}
            assert len(files) == len(tar.getmembers())
            assert tar.getmember("SideB/SideB").mode == 0o755
    platform = archive.name.removesuffix(".tar.gz").removesuffix(".zip").removeprefix(prefix).lower()
    prefix = "SideB/Side B.app/Contents/Resources/" if platform.startswith("macos-") else "SideB/"
    assert not any(name.endswith(".sbp") or "Plugins" in PurePosixPath(name).parts for name in files)
    for name in files:
        clean(name)
    notice = files["SideB/NOTICE.txt"]
    assert b"Local changes to the Skia renderer" in notice
    assert any(
        line.startswith(b"i-slint-renderer-skia-") and b"/LICENSES/" in line
        for line in notice.splitlines()
    )
    for key, data in files.items():
        if key.endswith(("/SideB", "/SideB.exe")):
            require_shipping_player(data)
    if "-macOS-" in archive.name:
        assert "SideB/Side B.app/Contents/MacOS/SideB" in files
        assert files["SideB/Side B.app/Contents/Resources/SideB.icns"].startswith(b"icns")
        return set(
            json.loads(files["SideB/Side B.app/Contents/Resources/sideb.catalog.json"])
        )
    expected = {"SideB/README.md", "SideB/NOTICE.txt", "SideB/sideb.catalog.json"}
    expected.update(
        {"SideB/SideB.exe", "SideB/portable.flag"}
        if "-Windows-" in archive.name
        else {"SideB/SideB", "SideB/SideB.svg"}
    )
    if "-Windows-" in archive.name:
        expected.update({"SideB/libEGL.dll", "SideB/libGLESv2.dll", "SideB/LICENSES.chromium.html", "SideB/LICENSE.electron.txt"})
        for lib in ("SideB/libEGL.dll","SideB/libGLESv2.dll"):
            pe = files[lib]
            offset = int.from_bytes(pe[60:64],"little")
            assert pe[:2] == b"MZ" and pe[offset:offset+6] == b"PE\0\0\x64\x86"
        assert b"ANGLE" in files["SideB/LICENSES.chromium.html"]
    assert set(files) == expected
    return set(json.loads(files["SideB/sideb.catalog.json"]))


def verify(folder):
    manifest = Path(__file__).resolve().parents[1] / "Cargo.toml"
    version = tomllib.loads(manifest.read_text(encoding="utf-8"))["workspace"]["package"]["version"]
    prefix = f"SideB-v{version}-"
    checksum = folder / (prefix + "SHA256SUMS.txt")
    if not checksum.exists():
        prefix = "SideB-"
        checksum = folder / "SHA256SUMS.txt"
    hashes = {}
    for line in checksum.read_text(encoding="ascii").splitlines():
        expected, name = line.split("  ", 1)
        assert name == Path(name).name and name not in hashes
        assert digest((folder / name).read_bytes()) == expected, name
        hashes[name] = expected
    assert set(hashes) == {
        p.name for p in folder.iterdir() if p.suffix in (".gz", ".zip", ".exe")
    }
    count = 0
    for file in folder.glob("*-Plugins.zip"):
        base = file.name.removesuffix("-Plugins.zip")
        platform = base.removeprefix(prefix).lower()
        pins = core(
            folder / (base + (".tar.gz" if platform.startswith("linux") else ".zip")), prefix
        )
        found = set()
        ids = set()
        with zipfile.ZipFile(file) as z:
            assert z.testzip() is None
            for name in z.namelist():
                if name in {"README.md", "NOTICE.txt"}:
                    continue
                clean(name)
                with zipfile.ZipFile(io.BytesIO(z.read(name))) as package:
                    raw = package.read("plugin.json")
                    m = json.loads(raw)
                    assert (
                        m["api"] == 1
                        and name == "Plugins/" + m["id"] + ".sbp"
                        and m["id"] not in ids
                    )
                    ids.add(m["id"])
                    payload = m.get("files", {})
                    assert set(package.namelist()) == set(payload) | {"plugin.json"}
                    assert len(package.namelist()) == 1 + len(payload)
                    for rel, expected in payload.items():
                        clean(rel)
                        assert digest(package.read(rel)) == expected
                    if m["kind"] in ("js-command", "js-lyrics", "js-provider", "js-ui"):
                        assert set(payload) == {"main.js"}
                    elif m["kind"] == "sidecar":
                        assert not payload
                    else:
                        assert m["platforms"] == [platform]
                        found.add(digest(raw))
        basics = json.loads(Path(__file__).with_name("essential-manifests.json").read_bytes())
        assert set(basics) == set(BASIC) - {"lrclib"}
        assert pins == found | set(basics.values())
        assert ids.isdisjoint(BASIC)
        assert {"cloudmusic", "ncm", "converter"} <= ids <= {"cloudmusic", "ncm", "converter", "effects"}
        print(platform, len(ids), "plugins,", len(pins), "native pins OK")
        count += 1
    assert count > 0
    for name in (prefix + "Source.zip", prefix + "SDK.zip"):
        if name in hashes:
            with zipfile.ZipFile(folder / name) as z:
                assert z.testzip() is None
                for f in z.namelist():
                    clean(f)
                if name == prefix + "Source.zip":
                    assert {
                        "SideB/src/controls.slint",
                        "SideB/src/player-controls.slint",
                        "SideB/src/preferences.slint",
                        "SideB/vendor/i-slint-renderer-skia/Cargo.toml",
                        "SideB/vendor/i-slint-renderer-skia/liquid.rs",
                        "SideB/vendor/i-slint-renderer-skia/contrast.sksl",
                        "SideB/vendor/i-slint-renderer-skia/flow.rs",
                        "SideB/vendor/i-slint-renderer-skia/flow.sksl",
                        "SideB/vendor/i-slint-renderer-skia/flow-output.sksl",
                        "SideB/vendor/i-slint-renderer-skia/flow-noise.bin",
                        "SideB/vendor/i-slint-renderer-skia/lyrics.rs",
                        "SideB/vendor/i-slint-renderer-skia/lyrics.sksl",
                        "SideB/vendor/i-slint-renderer-skia/lens.sksl",
                    } <= set(z.namelist())
    print(len(hashes), "archive checksums OK")


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("folder", type=Path, nargs="?")
    folder = cli.parse_args().folder
    if folder is None:
        root = Path(__file__).resolve().parents[1]
        manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
        folder = root / "dist" / manifest["workspace"]["package"]["version"]
    verify(folder)
