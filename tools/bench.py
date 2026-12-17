"""Measure paired Windows launches using disposable, offline plugin profiles."""
import argparse
import csv
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import time

import psutil


def launch(executable, home, catalog):
    ready = home / "ready"
    ready.unlink(missing_ok=True)
    env = dict(os.environ, SIDEB_HOME=str(home), SIDEB_CATALOG=str(catalog))
    start = time.perf_counter()
    with subprocess.Popen([executable, "--bench", "--demo"], env=env,
                          creationflags=subprocess.CREATE_NO_WINDOW) as child:
        try:
            while not ready.exists():
                if child.poll() is not None or time.perf_counter() - start > 10:
                    raise RuntimeError(f"No event loop for {executable}")
                time.sleep(.002)
            elapsed = (time.perf_counter() - start) * 1000
            process = psutil.Process(child.pid)
            time.sleep(.9)
            info = process.memory_full_info()
            children = len(process.children())
            if child.wait(timeout=7):
                raise RuntimeError(f"Benchmark exited with {child.returncode}")
            return elapsed, info.uss / 2**20, info.rss / 2**20, children
        finally:
            if child.poll() is None:
                child.terminate()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executables", type=Path, nargs="+")
    parser.add_argument("--profiles", type=Path, help="One fixture folder per executable stem")
    parser.add_argument("--runs", type=int, default=5)
    args = parser.parse_args()
    names = [exe.stem for exe in args.executables]
    if len(set(names)) != len(names) or args.runs < 1:
        parser.error("Pass distinct executable stems and a positive repeat count")
    output = Path("out/bench")
    output.mkdir(parents=True, exist_ok=True)
    samples = {name: [] for name in names}
    with tempfile.TemporaryDirectory() as tmp, (output / "bench.csv").open("w", newline="") as f:
        writer = csv.writer(f)
        fields = ["event_loop_ms", "private_ws_MiB", "rss_MiB", "children"]
        writer.writerow(["exe", "run", *fields, "display"])
        for name in names:
            home = Path(tmp) / name
            home.mkdir()
            if args.profiles:
                source = args.profiles / name
                shutil.copytree(source / "Plugins", home / "Plugins")
                catalog = source / "sideb.catalog.json"
                if catalog.exists():
                    shutil.copyfile(catalog, home / catalog.name)
        for run in range(args.runs + 1):
            for exe in args.executables[::1 if run % 2 == 0 else -1]:
                home = Path(tmp) / exe.stem
                row = launch(exe.resolve(), home, home / "sideb.catalog.json")
                writer.writerow([exe.stem, run, *row, (home / "ready").read_text()])
                f.flush()
                if run:
                    samples[exe.stem].append(row)
    for name, rows in samples.items():
        medians = [round(statistics.median(col), 2) for col in zip(*rows)]
        print(name, dict(zip(fields, medians)))


if __name__ == "__main__":
    main()
