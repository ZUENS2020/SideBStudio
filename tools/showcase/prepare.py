"""Prepare the exact Windows release and plugin set used for this report."""

import argparse
import json
import shutil
import sys
import zipfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import essentials

ZIP_SHA = "53696341b4f797aed9c1d827801376a963ff5687734b4aa8139ade7344c7e06d"
INDEX_SHA = "80a38e6df18abd66bb4c8e9cd84425efb90f22a029da42bb4f3ea0977ffbe0b5"
EXTRAS = {"favorites-first", "folder-mount", "quick-controls", "night-mode"}
WINDOWS = "windows-x86_64"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("portable", type=Path, help="SideB-v2.2.0-Windows-x86_64.zip")
    parser.add_argument("output", type=Path, help="New directory for release/ and extras/")
    args = parser.parse_args()
    if essentials.sha(args.portable.read_bytes()) != ZIP_SHA:
        parser.error("Expected the original Side B 2.2.0 portable zip")
    args.output.mkdir(parents=True, exist_ok=False)
    stage = args.output / "release"
    packages = stage / "Plugins"
    packages.mkdir(parents=True)
    with zipfile.ZipFile(args.portable) as archive:
        for name in (
            "SideB.exe",
            "libGLESv2.dll",
            "libEGL.dll",
            "portable.flag",
            "sideb.catalog.json",
        ):
            (stage / name).write_bytes(archive.read(f"SideB/{name}"))

    # Keep the release catalog unchanged. Only preinstall the three defaults.
    essentials.materialize(WINDOWS)
    pins = essentials.pins(WINDOWS)
    for name, pin in pins.items():
        source = essentials.CACHE / (pin["sha256"] + ".sbp")
        shutil.copyfile(source, packages / f"{name}.sbp")

    registry = json.loads(essentials.LOCK.read_bytes())["registry"]
    raw = essentials.fetch(f"SideB-Plugins/{registry}/index.json", INDEX_SHA)
    extras = args.output / "extras"
    extras.mkdir()
    for item in json.loads(raw)["packages"]:
        name = item["id"]
        if name not in EXTRAS or item["commit"] != pins["javascript"]["commit"]:
            continue
        assert item["repository"] == "ZUENS2020/SideB-Official-Plugins"
        path = f"SideB-Official-Plugins/{item['commit']}/{item['path']}"
        (extras / f"{name}.sbp").write_bytes(essentials.fetch(path, item["sha256"]))
    assert {p.stem for p in extras.glob("*.sbp")} == EXTRAS
    print("SideB.exe", essentials.sha((stage / "SideB.exe").read_bytes()))


if __name__ == "__main__":
    main()
