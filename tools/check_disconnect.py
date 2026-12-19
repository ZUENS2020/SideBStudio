"""Run the view-tests disconnect probe with the generated demo library only."""

import argparse
import json
import os
import sqlite3
import subprocess
import tempfile
from pathlib import Path


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("executable", type=Path)
    args = cli.parse_args()
    exe = args.executable.resolve(strict=True)
    library = Path("out/showcase/After Hours").resolve(strict=True)
    assert (library / "01 Afterglow.mp3").is_file()
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        (home / "test-ui.flag").touch()
        (home / "shortcuts.json").write_text(
            json.dumps({"global": False, "media": False, "bindings": [""] * 18})
        )
        # A seeded library prevents first-run downloads.
        db = sqlite3.connect(home / "library.sqlite")
        db.close()
        env = dict(
            os.environ,
            SIDEB_HOME=tmp,
            SIDEB_W="2560",
            SIDEB_H="1440",
            SLINT_SCALE_FACTOR="1",
            SIDEB_PROBE="disconnect",
            SIDEB_TEST_LIBRARY=str(library),
        )
        app = subprocess.run([exe, "--view-test"], env=env, cwd=exe.parent, timeout=30, check=False)
        failure = home / "view-error.txt"
        if failure.exists():
            raise RuntimeError(failure.read_text(encoding="utf-8"))
        app.check_returncode()
        assert (home / "success").is_file()
        db = sqlite3.connect(home / "library.sqlite")
        try:
            session = json.loads(db.execute("SELECT v FROM kv WHERE k='session'").fetchone()[0])
        finally:
            db.close()
        assert session["cursor"] == 0 and len(session["queue"]) == 12
        assert 30 <= session["pos"] < 34 and sum(session["counts"].values()) == 1
        print("PASS: output loss, pause, seek, resume, queue and play count")


if __name__ == "__main__":
    main()
