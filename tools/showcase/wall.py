"""Exercise the cover wall with the local demo tracks on an isolated desktop."""

import argparse
import csv
import json
import shutil
import sqlite3
import subprocess
import tempfile
import wave
from contextlib import closing
from itertools import pairwise
from pathlib import Path
from statistics import median
from typing import NamedTuple


def stress_library(home):
    """Force distinct image sources even with a small generated music library."""
    from PIL import Image

    folder = home / "covers"
    folder.mkdir()
    tracks = []
    for i in range(420):
        source = folder / f"{i:03}.wav"
        with wave.open(str(source), "wb") as audio:
            audio.setparams((1, 2, 16000, 0, "NONE", ""))
            audio.writeframes(bytes(32000))
        color = (i * 107 % 256, i * 59 % 256, (i * 19 + i // 256) % 256)
        Image.new("RGB", (768, 768), color).save(source.with_suffix(".jpg"))
        tracks.append(dict(path=str(source), title=f"Sample {i}", artist="Test",
                           album=f"Cover {i}", seconds=1))
    settings = dict(roots=[], queue=list(range(len(tracks))), cursor=0, volume=0., pos=0.)
    # A SQLite transaction context commits but keeps the Windows handle open.
    with closing(sqlite3.connect(home / "library.sqlite")) as db, db:
        db.executemany(
            "UPDATE kv SET v=? WHERE k=?",
            [(json.dumps(tracks), "tracks"), (json.dumps(settings), "session")],
        )


def motion_samples(folder):
    """Return drawing rate and sorted frame intervals for each gesture."""
    stamps = []
    with (folder / "draws.csv").open() as file:
        for t, event, _ in csv.reader(file):
            if event in ("pan", "zoom", "dense"):
                name = event
                stamps = []
            elif event == "draw":
                stamps.append(int(t))
            elif event in ("end", "zoom-end"):
                assert len(stamps) > 1, "No motion samples"
                gaps = sorted((b - a) / 1000 for a, b in pairwise(stamps))
                fps = len(gaps) * 1_000_000 / (stamps[-1] - stamps[0])
                yield name, fps, gaps


def pacing(folder):
    for name, fps, gaps in motion_samples(folder):
        print(f"{name} | {fps:.1f} draws/s | p95 {gaps[int(len(gaps)*.95)]:.2f} ms"
              f" | p99 {gaps[int(len(gaps)*.99)]:.2f} ms | max {gaps[-1]:.2f} ms")


class ZoomSample(NamedTuple):
    ticks: int
    before: int
    final: int
    ready_ms: float
    after_ms: float
    undersized: int


def zoom_samples(folder):
    """How long the artwork under the pointer remains below display resolution."""
    with (folder / "draws.csv").open() as file:
        wheels = []
        for us, event, value in csv.reader(file):
            if event == "zoom-from":
                before = int(value)
                frames = []
            elif event == "wheel-in":
                wheels.append(int(us))
            elif event == "screen-px":
                screen = int(value)
            elif event == "texture-px" and wheels:
                frames.append((int(us), int(value), screen))
            elif event == "zoom-done":
                final = int(value)
                assert frames and frames[-1][1] == final
                # A small original can reach its native resolution before it
                # fills the enlarged sleeve. Measure only achievable detail.
                needed = min(frames[-1][2], final)
                sharp = next(t for t, px, _ in frames if px >= needed)
                soft = sum(px < min(final, width) for _, px, width in frames)
                yield ZoomSample(
                    len(wheels), before, final,
                    (sharp - wheels[0]) / 1000,
                    max(0, sharp - wheels[-1]) / 1000, soft,
                )
                wheels.clear()


def zoom_pacing(folder):
    for sample in zoom_samples(folder):
        print(f"zoom | {sample.ticks} ticks | {sample.before} -> {sample.final} px"
              f" | ready {sample.ready_ms:.1f} ms from first tick"
              f" | {sample.after_ms:.1f} ms after last"
              f" | {sample.undersized} undersized frames")


def run(exe, mode, home, output):
    import session
    from qhd import HEIGHT, WIDTH, private_working_set

    (home / "test-ui.flag").touch()

    def spawn(_cmd, cwd, env):
        if mode in ("stress", "zoom-stress"):
            stress_library(home)
            probe = "artwork-drag" if mode == "stress" else "wall-zoom"
        elif mode.startswith("artwork"):
            probe = mode
        else:
            probe = "wall" if mode == "ui" else "wall-" + mode
        env.update(SIDEB_W=str(WIDTH), SIDEB_H=str(HEIGHT), SIDEB_REQUIRE_LENS="1",
                   SIDEB_PROBE=probe)
        return subprocess.Popen([exe, "--view-test"], env=env, cwd=cwd,
                                creationflags=subprocess.CREATE_NO_WINDOW)

    samples = {}
    with session.launch(home, spawn=spawn) as app:
        try:
            for _ in range(600):
                try:
                    app.wait(timeout=.1)
                    break
                except subprocess.TimeoutExpired:
                    if mode == "lifecycle" and (home / "phase").exists():
                        tag = (home / "phase").read_text()
                        if tag:
                            try:
                                mib = private_working_set(app.pid) / 2**20
                            except OSError:
                                if app.poll() is not None:
                                    break
                                raise
                            samples.setdefault(tag, []).append(mib)
            else:
                raise TimeoutError(mode)
        finally:
            if app.poll() is None:
                app.kill()

    if (home / "view-error.txt").exists():
        raise RuntimeError((home / "view-error.txt").read_text(encoding="utf-8"))
    assert app.returncode == 0, (mode, app.returncode)
    if mode == "film":
        assert (home / "film.mp4").stat().st_size > 0
    else:
        assert (home / "success").is_file()
    if mode in ("pan", "artwork-drag", "stress"):
        pacing(home)
    if mode in ("zoom", "zoom-stress"):
        zoom_pacing(home)
    if mode == "artwork":
        with (home / "draws.csv").open() as file:
            start = 0
            for us, event, count in csv.reader(file):
                if event.endswith("-settled") or event == "home-again":
                    print(f"{event} | {(int(us) - start)/1000:.1f} ms | {count} images")
                elif event != "draw" and not event.endswith("-art"):
                    start = int(us)
    if mode == "lifecycle":
        for tag, values in samples.items():
            print(f"{tag} | private working set, last 5 samples {median(values[-5:]):.1f} MiB")
    target = output / mode
    target.mkdir(parents=True, exist_ok=True)
    for pattern in ("*.png", "*.mp4", "draws.csv", "samples.csv", "viewport.csv"):
        for file in home.glob(pattern):
            shutil.copy2(file, target / file.name)
    print("PASS", mode, target)


def main():
    import session

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--stage", type=Path, default=session.STAGE)
    parser.add_argument("--out", type=Path, default=Path("out/cover-wall"))
    parser.add_argument(
        "--modes", nargs="+",
        choices=["ui", "hover", "lifecycle", "pan", "film", "artwork", "artwork-drag", "stress",
                 "zoom", "zoom-stress"],
        default=["ui", "hover", "lifecycle", "pan"],
    )
    args = parser.parse_args()
    session.STAGE = args.stage.resolve(strict=True)
    exe = args.executable.resolve(strict=True)
    for mode in args.modes:
        with tempfile.TemporaryDirectory() as temp:
            run(exe, mode, Path(temp), args.out)


if __name__ == "__main__":
    main()
