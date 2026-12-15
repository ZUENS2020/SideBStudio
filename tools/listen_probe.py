"""Render and measure the native Side B playback view with an isolated, muted index.

Build the workspace with view-tests and stage its matching plugin packages.
Give a cached library on the command line. Audio remains untouched.
"""

import argparse
import itertools
import json
import os
import shutil
import sqlite3
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

import psutil
from test_profile import provision

# Original fixture, independent of the lyrics of any song played in the test.
WORDS = """[00:00.00]透过橱窗的光
[00:02.00]夜班列车驶向远方
[00:04.00]清晨的车站
[00:06.00]<00:06.00>我在<00:06.72>下一站<00:07.84>等你<00:08.65>
[00:06.00]At the next stop
[00:08.80]<00:08.80>风从<00:09.38>街道<00:10.00>那边<00:10.61>吹来<00:11.32>
[00:08.80]A breeze down the avenue
[00:11.40]<00:11.40>城市<00:12.10>还没有<00:13.00>醒<00:14.00>
[00:11.40]While the city sleeps
[00:14.20]月の下で
[00:16.80]窗外是蓝色的海
[00:19.00]慢一点
[00:22.00]再慢一点
[00:26.00]Across the quiet waterfront
[00:30.00]我听见一场雨穿过了安静的旧城
[00:34.00]晚风停了
[00:37.00]"""
DUET = """<tt xmlns:ttm="http://www.w3.org/ns/ttml#metadata" xmlns:it="urn:sideb:test">
<head><translation><text for="D">At the next stop</text></translation></head>
<body><div>
<p begin="3.0s" end="4.2s" ttm:agent="one">清晨的车站</p>
<p begin="4.3s" end="5.7s" ttm:agent="two">听见了吗</p>
<p begin="6.0s" end="9.4s" ttm:agent="one" it:key="D">
<span begin="6.0s" end="6.55s">我在</span><span begin="6.55s" end="7.3s">下一站</span><span begin="7.3s" end="9.4s">等你</span>
<span ttm:role="x-bg"><span begin="6.2s" end="6.75s">（等</span><span begin="6.75s" end="8.65s">你）</span></span>
</p>
<p begin="9.8s" end="11s" ttm:agent="two">你在那边吗</p>
<p begin="19.3s" end="22s" ttm:agent="one">车厢里的风</p>
<p begin="23s" end="25s" ttm:agent="two">月の下で</p>
</div></body></tt>"""


def seed(src, root, track, fixture, full_queue=False, duet=False, search=False):
    db = sqlite3.connect(root / "library.sqlite")
    origin = sqlite3.connect(Path(src).resolve().as_uri() + "?mode=ro", uri=True)
    origin.backup(db)
    origin.close()
    songs = json.loads(db.execute("select v from kv where k='tracks'").fetchone()[0])
    first = next(i for i, t in enumerate(songs) if track.lower() in t["title"].lower())
    other = next(
        i
        for i, t in enumerate(songs)
        if t["path"] != songs[first]["path"] and Path(t["path"]).is_file()
    )
    settings = {
        "queue": [first, other],
        "volume": 0.0,
        "pos": 6.05 if fixture else 49.0,
        "roots": [str(root)],
    }
    if search or full_queue:
        settings["roots"] = [str(Path(songs[first]["path"]).parent)]
    if full_queue:
        settings["queue"] = [first] + [i for i in range(len(songs)) if i != first]
    if fixture:
        lrc = root / ("voices.ttml" if duet else "typography-test.lrc")
        lrc.write_text(DUET if duet else WORDS, encoding="utf8")
        settings["lyric_files"] = {songs[first]["path"]: str(lrc)}
    db.execute(
        "insert or replace into kv values ('session',?)", (json.dumps(settings),)
    )
    db.commit()
    db.close()


def timing(dst, length=3200):
    report = dst / "draws.csv"
    if not report.exists():
        return
    hz_file = dst / "refresh.csv"
    hz = int(hz_file.read_text()) if hz_file.exists() else 0
    print("window", (dst / "viewport.csv").read_text().replace(",", "x"), "Hz", hz)
    rows = [
        (int(t) / 1000, k, int(c) / 1000)
        for t, k, c in (line.split(",") for line in report.read_text().splitlines())
    ]
    origin = next((t for t, k, c in rows if k == "begin"), 0)
    bounds = [(t, k) for t, k, c in rows if k not in ("handler", "draw", "begin")]
    offset = dst / "home-shift.csv"
    if offset.exists():
        displacement = abs(float(offset.read_text()))
        print("home wheel displacement", round(displacement, 2), "logical px")
        if displacement < 1:
            # At a tall window size the complete home page fits without scrolling.
            bounds = [(t, k) for t, k in bounds if not k.startswith("grid_")]
    if not bounds:
        bounds = [(origin + 2600, "playing")]
    for t, k in bounds:
        # Match each Slint transition. Unrelated thumbnail arrivals after a page
        # settles are not gaps in the animation. First frame time is kept separately.
        span = {
            "reflection": 1550,
            "grid_down": 920,
            "grid_up": 920,
            "scroll": 1320,
            "playing": length,
            "songs": 280,
            "albums": 280,
            "songs2": 280,
            "open": 420,
            "return": 380,
            "reopen": 420,
            "back": 380,
            "queue": 320,
            "dismiss": 320,
            "menu": 250,
            "close_menu": 250,
        }.get(k, 480)
        frames = [
            v for v, name, c in rows if name == "draw" and t <= v - c and v < t + span
        ]
        cost = next(
            (c for v, name, c in rows if name == "handler" and t <= v < t + span), 0
        )
        gaps = sorted(b - a for a, b in itertools.pairwise(frames))
        if gaps:
            print(
                f"{k:<12} input {cost:5.1f} first {frames[0] - t:5.1f} ms, {len(frames)} draws, {1000 * len(gaps) / sum(gaps):4.1f}/s, median {statistics.median(gaps):4.1f} p95 {gaps[int(len(gaps) * 0.95)]:4.1f} worst {gaps[-1]:4.1f} ms, >33.4 {sum(g > 33.4 for g in gaps)}"
            )
        else:
            print(k, round(cost, 2), "ms, insufficient renderer callbacks")

    if (dst / "layers.csv").is_file() and bounds[0][1] == "playing":
        start = bounds[0][0]
        layers = [
            (int(t) / 1000, k, int(c) / 1000)
            for t, k, c in (
                line.split(",")
                for line in (dst / "layers.csv").read_text().splitlines()
            )
            if start < int(t) / 1000 < start + length
        ]
        for label, match in [("background", {"flow"}), ("lyrics", {"rows", "karaoke"})]:
            items = [(t, c) for t, k, c in layers if k in match]
            if not items:
                continue
            lat = sorted(c for t, c in items)
            gaps = sorted(b[0] - a[0] for a, b in itertools.pairwise(items))
            print(
                f"{label:<12} {len(items) * 1000 / length:5.1f}/s, latency median {statistics.median(lat):.2f} ms, p95 {lat[int(len(lat) * 0.95)]:.2f}, p95 gap {gaps[int(len(gaps) * 0.95)] if gaps else 0:.2f} ms"
            )


def composition(dst, span):
    """Match desktop pixels to *issued* IDs, including 12-bit counter wraps.

    The opening transition can briefly pass through a valid marker colour.
    Lock on the first low, increasing sequence before measuring, and require
    a complete time window rather than extrapolating short visible fragments.
    """
    origin = next(
        int(t)
        for t, k, c in (
            x.split(",") for x in (dst / "draws.csv").read_text().splitlines()
        )
        if k == "begin"
    )
    issued = {
        int(i): (int(t) - origin) / 1000
        for t, i in (x.split(",") for x in (dst / "tiles.csv").read_text().splitlines())
    }
    raw = [
        (float(t) * 1000, int(i), int(n))
        for t, i, n in (
            x.split(",") for x in (dst / "composed.csv").read_text().splitlines()
        )
    ]
    sync = next(
        (
            p
            for p in range(len(raw) - 3)
            if raw[p][1] < 256
            and all(0 < raw[j + 1][1] - raw[j][1] < 10 for j in range(p, p + 3))
        ),
        None,
    )
    if sync is None:
        raise RuntimeError("No visible start sequence on the test window")
    first, initial, _ = raw[sync]
    reference = first - issued[initial]
    observed = []
    previous = -1
    for present, code, count in raw[sync:]:
        # Disambiguate identical codes one whole counter period apart.
        # Retain all gaps, including skipped and coalesced frames.
        options = [i for i in range(code, len(issued), 4096) if i > previous]
        if not options:
            continue
        i = min(options, key=lambda k: abs(present - issued[k] - reference))
        if abs(present - issued[i] - reference) > 750:
            continue
        previous = i
        if 2600 <= issued[i] < 2600 + span:
            observed.append((present, i, count))
    if len(observed) < 30 or observed[-1][0] - observed[0][0] < span - 200:
        raise RuntimeError("Test window was not visible for the entire sample")
    # Minification, color transforms or a sampling point near an adjacent
    # texel can selectively erase the same IDs on every counter cycle.
    # An apparently long enough trace can then badly undercount frames.
    if len(observed) >= 256:
        histogram = [0] * 16
        for _, index, _ in observed:
            histogram[index & 15] += 1
        if histogram.count(0) >= 3:
            raise RuntimeError(
                f"Missing bands of desktop marker IDs: {histogram}. "
                "Check the sampling point, display scale and color processing."
            )
    gaps = sorted(b[0] - a[0] for a, b in itertools.pairwise(observed))
    print(
        f"composited   {1000 * len(observed) / span:5.1f}/s {len(observed)} unique frames over {span / 1000:g}s, median {statistics.median(gaps):.2f} p95 {gaps[int(len(gaps) * 0.95)]:.2f} worst {gaps[-1]:.2f} ms. Capture coalesced {sum(n > 1 for t, i, n in observed)} samples."
    )
    return observed


def run():
    a = argparse.ArgumentParser()
    a.add_argument("source", nargs="?", default="out/profile/library.sqlite")
    a.add_argument("--song", default="Starship Velociraptor")
    a.add_argument("--real", action="store_true")
    a.add_argument("--size", default="1280x960")
    a.add_argument(
        "--mode",
        default="capture",
        choices=[
            "capture",
            "film",
            "ink",
            "perf",
            "stress",
            "voices",
            "search",
            "bar",
            "smooth",
            "flow",
            "modes",
        ],
    )
    a.add_argument("--dest", default="out/listen")
    a.add_argument("--stage", default=None)
    a.add_argument(
        "--fullscreen",
        action="store_true",
        help="Use actual fullscreen mode on the current display.",
    )
    a.add_argument(
        "--desktop-meter",
        type=Path,
        help="Path to tools/desktop_meter.cpp built with MSVC. Use on Windows with --mode perf.",
    )
    a.add_argument(
        "--long",
        action="store_true",
        help="Measure 12 seconds rather than 3.2 seconds of playback.",
    )
    a.add_argument(
        "--gpu-preview",
        action="store_true",
        help="Capture the Slint OpenGL surface at 60 fps in Windows film mode.",
    )
    arg = a.parse_args()
    if arg.gpu_preview and (arg.mode != "film" or os.name != "nt"):
        a.error("--gpu-preview requires Windows and --mode film")
    if arg.long and arg.mode != "perf":
        a.error("--long requires --mode perf")
    span = 12000 if arg.long else 3200
    extra = (span - 3200) / 1000
    if arg.desktop_meter and (
        os.name != "nt" or not arg.desktop_meter.is_file() or arg.mode != "perf"
    ):
        a.error("Use the compiled desktop meter on Windows with --mode perf.")
    w, h = arg.size.split("x")
    Path("out").mkdir(exist_ok=True)
    dst = Path(arg.dest)
    dst.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=Path("out").resolve()) as tmp:
        p = Path(tmp)
        catalog = provision(tmp, arg.stage)
        exe = Path(catalog).parent / ("SideB.exe" if os.name == "nt" else "SideB")
        seed(
            arg.source,
            p,
            arg.song,
            not arg.real,
            arg.mode in ("film", "search", "bar"),
            arg.mode == "voices",
            arg.mode == "search",
        )
        start = time.monotonic()
        job = subprocess.Popen(
            [exe, "--view-test"],
            env=dict(
                os.environ,
                SIDEB_CATALOG=catalog,
                SIDEB_HOME=tmp,
                SIDEB_PROBE=arg.mode,
                **({"SIDEB_TEST_FULLSCREEN": "1"} if arg.fullscreen else {}),
                **({"SIDEB_DESKTOP_METER": "1"} if arg.desktop_meter else {}),
                **({"SIDEB_QA_LONG": "1"} if arg.long else {}),
                **({"SIDEB_GPU_PREVIEW": "1"} if arg.gpu_preview else {}),
                SIDEB_W=w,
                SIDEB_H=h,
            ),
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            cwd=p,
        )
        proc = psutil.Process(job.pid)
        samples = []
        ready = None
        trace = None
        try:
            if arg.desktop_meter:
                # Attach after sizing. Initial window placement may still be on another monitor.
                while (
                    not (p / "testing").is_file()
                    and job.poll() is None
                    and time.monotonic() - start < 8
                ):
                    time.sleep(0.01)
                time.sleep(0.12)
                with (p / "composed.csv").open("wb") as capture:
                    trace = subprocess.Popen(
                        [arg.desktop_meter, str(job.pid)],
                        stdout=capture,
                        creationflags=subprocess.CREATE_NO_WINDOW,
                    )
            while job.poll() is None:
                if time.monotonic() - start > 38:
                    raise TimeoutError()
                try:
                    if ready is None and (p / "testing").exists():
                        ready = time.monotonic()
                    c = proc.cpu_percent(interval=0.25) / psutil.cpu_count()
                    mem = proc.memory_full_info().uss / 1048576
                    samples.append((time.monotonic() - (ready or start), c, mem))
                except (psutil.NoSuchProcess, psutil.AccessDenied):
                    if job.poll() is not None:
                        break
                    continue
            code = job.wait()
            if code != 0:
                log = p / "view-error.txt"
                raise RuntimeError(
                    log.read_text(encoding="utf8")
                    if log.is_file()
                    else f"view test exited with {code}"
                )
        finally:
            if job.poll() is None:
                job.terminate()
                job.wait()
            if trace:
                try:
                    code = trace.wait(timeout=20)
                    if code:
                        print("No desktop sample, meter exit", code)
                finally:
                    if trace.poll() is None:
                        trace.terminate()
                        trace.wait()
        data = [
            tuple(map(int, x.split(",")))
            for x in (p / "frames.csv").read_text().splitlines()
        ]
        for path in p.iterdir():
            if path.suffix in (".csv", ".png", ".mp4"):
                shutil.copy2(path, dst / path.name)
        if arg.mode in {"smooth", "perf", "bar"}:
            timing(dst, span)
        if arg.desktop_meter:
            composition(dst, span)
        if arg.mode == "perf":
            peak = [s for s in samples if 2.3 < s[0] < 6.8 + extra]
            before = [s for s in samples if 8.54 + extra < s[0] < 9.35 + extra]
            frames = [
                (a, c) for a, c in data if 1_500_000 < a < 6_000_000 + extra * 1_000_000
            ]
            assert len(frames) > 16 and peak and before
            print(
                "playing mean % of machine / median USS MiB",
                round(statistics.mean(s[1] for s in peak), 3),
                round(statistics.median(s[2] for s in peak), 2),
            )
            print("paused mean %", round(statistics.mean(s[1] for s in before), 3))
            print(
                "updates per second",
                round(len(frames) / (4.5 + extra), 1),
                "view preparation median ms",
                statistics.median(c for _, c in frames) / 1000,
            )
        if arg.mode == "bar":
            for name, start, stop in [("reflection", 1.3, 2.4), ("wheel", 4.2, 6.1)]:
                active = [s for s in samples if start <= s[0] <= stop]
                if active:
                    print(
                        name, "mean % of machine / median USS MiB",
                        round(statistics.mean(s[1] for s in active), 3),
                        round(statistics.median(s[2] for s in active), 2),
                    )
        print("checked", arg.size, arg.mode, len(data), "playback updates", flush=True)


if __name__ == "__main__":
    run()
