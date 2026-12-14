"""Startup measurements from process creation to complete Slint snapshots."""

import argparse
import json
import os
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import psutil
from test_profile import provision


def run(stage, home, catalog):
    for marker in ("first", "loaded", "settled", "success"):
        (home / marker).unlink(missing_ok=True)
    exe = stage / ("SideB.exe" if os.name == "nt" else "SideB")
    env = dict(
        os.environ,
        SIDEB_HOME=str(home),
        SIDEB_CATALOG=str(catalog),
        SIDEB_PROBE="startup",
    )
    start = time.perf_counter()
    with subprocess.Popen([exe, "--view-test"], env=env) as child:
        try:
            app = psutil.Process(child.pid)

            def wait(marker):
                path = home / marker
                while not (path.is_file() and path.stat().st_size > 0):
                    if child.poll() is not None or time.perf_counter() - start > 60:
                        raise RuntimeError(
                            "No snapshot. Check the view-tests build and profile."
                        )
                    time.sleep(0.002)
                return round((time.perf_counter() - start) * 1000, 1)

            first = wait("first")
            loaded = wait("loaded")
            settled = wait("settled")
            time.sleep(0.6)
            mem = round(app.memory_full_info().uss / 1048576, 2)
            cpu = app.cpu_percent(interval=1)
            assert child.wait(timeout=6) == 0 and (home / "success").exists()
            return [
                first,
                loaded,
                settled,
                mem,
                cpu,
                int((home / "loaded").read_text()),
            ]
        finally:
            if child.poll() is None:
                child.terminate()
                child.wait()


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--stage", type=Path, default=Path("out/dev"))
    p.add_argument("--library", type=Path, required=True)
    p.add_argument("--count", type=int, default=5)
    args = p.parse_args()
    stage = args.stage.resolve()
    assert args.count > 0 and args.library.is_dir()
    print(
        "first snapshot ms, index snapshot ms, visible art ms, idle USS MiB, idle % of one CPU, count"
    )
    for ids in ((), ("ncm",), ("ncm", "lyrics", "translation")):
        with tempfile.TemporaryDirectory() as tmp:
            home = Path(tmp)
            catalog = provision(tmp, stage, ids)
            (home / "player.json").write_text(
                json.dumps({"root": str(args.library.resolve()), "volume": 0})
            )
            print(ids, "initial", run(stage, home, catalog), flush=True)
            rows = [run(stage, home, catalog) for _ in range(args.count)]
            assert all(row[5] == rows[0][5] for row in rows)
            print(
                ids,
                "warm median",
                [statistics.median(vals) for vals in zip(*rows)],
                "samples",
                rows,
                flush=True,
            )


if __name__ == "__main__":
    main()
