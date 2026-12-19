"""Measure the time between native draws on two view-tests builds.

Run via tools/isolated.py. The test variant timestamps redraws on the UI
thread. This measures app frame pacing, not physical monitor presentation.
"""
import argparse
import csv
import hashlib
import json
import shutil
import subprocess
import tempfile
from itertools import pairwise
from math import ceil
from pathlib import Path
from statistics import median

import session
from qhd import HEIGHT, WIDTH, provision_extras


def summarize(folder: Path):
    with (folder / "draws.csv").open() as file:
        records = [(int(t), kind, int(cost)) for t, kind, cost in csv.reader(file)]
    origin = next(t for t, kind, _ in records if kind == "begin")
    # Start 1.3 s after the player begins. Stop before the pause transition.
    start = origin + 2_600_000
    end = start + 12_000_000
    stamps = [t for t, kind, _ in records if kind == "draw" and start <= t < end]
    assert len(stamps) >= 2 and stamps[-1] - stamps[0] >= 11_900_000, "missing playback"
    gaps = sorted((t1 - t0) / 1000 for t0, t1 in pairwise(stamps))
    return {
        "frames": len(stamps),
        "fps": (len(stamps) - 1) * 1_000_000 / (stamps[-1] - stamps[0]),
        "median_ms": median(gaps),
        "p95_ms": gaps[ceil(.95 * len(gaps)) - 1],
        "p99_ms": gaps[ceil(.99 * len(gaps)) - 1],
        "worst_ms": max(gaps),
        "over_16ms": sum(t > 16 for t in gaps),
    }


def measure(executable: Path, dest: Path, extras):
    dest.mkdir()
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        if extras:
            provision_extras(home, extras)

        def spawn(_cmd, cwd, env):
            env.update(SIDEB_W=str(WIDTH), SIDEB_H=str(HEIGHT), SIDEB_PROBE="perf", SIDEB_QA_LONG="1")
            return subprocess.Popen([executable, "--view-test"], env=env, cwd=home,
                                    creationflags=subprocess.CREATE_NO_WINDOW)

        with session.launch(home, spawn=spawn) as app:
            try:
                code = app.wait(timeout=38)
            finally:
                if app.poll() is None:
                    app.terminate()
        if code:
            error = home / "view-error.txt"
            raise RuntimeError(error.read_text(encoding="utf8") if error.exists() else code)
        assert (home / "viewport.csv").read_text() == f"{WIDTH},{HEIGHT}"
        for file in home.glob("*.csv"):
            shutil.copyfile(file, dest / file.name)
        return summarize(dest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", type=Path)
    parser.add_argument("candidate", type=Path)
    parser.add_argument("--stage", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--extras", type=Path)
    parser.add_argument("--runs", type=int, default=2)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("Specify at least one run")
    session.STAGE = args.stage.resolve()
    assert len(list(session.LIB.glob("*.mp3"))) == 12
    variants = [("baseline", args.baseline), ("candidate", args.candidate)]
    if args.extras:
        variants.append(("extras", args.candidate))
    args.output.mkdir(parents=True)
    hashes = {name: hashlib.sha256(exe.read_bytes()).hexdigest() for name, exe in variants}
    (args.output / "builds.json").write_text(json.dumps(hashes, indent=2))
    results = {}
    for n in range(args.runs):
        for name, exe in (variants if n % 2 == 0 else reversed(variants)):
            key = f"{name}-{n + 1}"
            result = measure(exe.resolve(), args.output / key, args.extras if name == "extras" else None)
            results[key] = result
            (args.output / "summary.json").write_text(json.dumps(results, indent=2))
            print(key, result, flush=True)
    for name, exe in variants:
        assert hashes[name] == hashlib.sha256(exe.read_bytes()).hexdigest()


if __name__ == "__main__":
    main()
