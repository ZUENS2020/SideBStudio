"""Exercise the shipping host and optional NCM worker with disposable profiles.

Run only on trusted archives produced by tools/package.py. This checks the
actual portable ZIP / tarball independently of the view-tests application.
"""

import argparse
import json
import os
import shutil
import sqlite3
import subprocess
import tarfile
import tempfile
import zipfile
from pathlib import Path

from bundles import host_target
from test_profile import provision
from verify_release import core, require_shipping_player


def test(folder, library, expected_ncm, output):
    target = host_target()
    windows = target.startswith("windows-")
    if not windows and not target.startswith("linux-"):
        raise ValueError("This probe runs on Windows or Linux")
    label = "Windows" if windows else "Linux"
    prefix = "SideB-" + label + "-" + target.split("-")[1]
    package = folder / (prefix + (".zip" if windows else ".tar.gz"))
    core(package)
    with tempfile.TemporaryDirectory(prefix="sideb-archive-") as temp:
        root = Path(temp)
        if windows:
            with zipfile.ZipFile(package) as z:
                z.extractall(root)
        else:
            with tarfile.open(package) as z:
                z.extractall(root, filter="data")
        app = root / "SideB"
        exe = app / ("SideB.exe" if windows else "SideB")
        require_shipping_player(exe.read_bytes())
        assert os.access(exe, os.X_OK)
        cases = [("clean", ()), ("ncm", ("ncm",))]
        for name, plugins in cases:
            if plugins:
                with zipfile.ZipFile(folder / (prefix + "-Plugins.zip")) as z:
                    z.extract("Plugins/ncm.sbp", app)
            home = root / name
            scenes = home / "out"
            scenes.mkdir(parents=True)
            pin = provision(home, app, plugins)
            (home / "player.json").write_text(
                json.dumps({"root": str(library), "volume": 0.0}), encoding="utf-8"
            )
            env = dict(
                os.environ,
                SIDEB_CATALOG=pin,
                SIDEB_HOME=str(home),
                SIDEB_DESKTOP_METER="1",
                SIDEB_PROBE="perf",
            )
            env.pop("SIDEB_TEST_LIBRARY", None)
            subprocess.run(
                [exe, "--view-test", "--snapshot"],
                env=env,
                cwd=home,
                timeout=35,
                check=True,
                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            )
            for marker in ("testing", "tiles.csv", "draws.csv"):
                assert not (home / marker).exists(), marker
            for scene in (15, 1, 2, 14):
                image = scenes / f"scene{scene}.png"
                assert image.read_bytes().startswith(b"\x89PNG")
                if output:
                    output.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(image, output / f"{name}-{scene}.png")
            db = sqlite3.connect(
                (home / "library.sqlite").as_uri() + "?mode=ro", uri=True
            )
            try:
                tracks = json.loads(
                    db.execute("select v from kv where k='tracks'").fetchone()[0]
                )
            finally:
                db.close()
            active = [t for t in tracks if not t.get("offline")]
            ncm = [
                t
                for t in active
                if t["path"].lower().endswith(".ncm") and t["seconds"] > 0
            ]
            assert len(ncm) == (expected_ncm if plugins else 0), (name, len(ncm))
            print(
                f"{target} {name}: {len(active)} active, {len(ncm)} NCM, native UI OK, no test marker",
                flush=True,
            )


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("folder", type=Path)
    parser.add_argument("--library", type=Path, required=True)
    parser.add_argument("--ncm", type=int, required=True)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    assert args.library.is_dir()
    test(args.folder.resolve(), args.library.resolve(), args.ncm, args.output)
