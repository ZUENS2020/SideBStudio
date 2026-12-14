"""Render and measure the native Side B playback view with an isolated, muted index.

Build the workspace with view-tests and stage its matching plugin packages.
Give a cached library on the command line. Audio remains untouched.
"""

import argparse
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
    if search:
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


def run():
    a = argparse.ArgumentParser()
    a.add_argument("source", nargs="?", default="out/profile/library.sqlite")
    a.add_argument("--song", default="Starship Velociraptor")
    a.add_argument("--real", action="store_true")
    a.add_argument("--size", default="1280x960")
    a.add_argument(
        "--mode",
        default="capture",
        choices=["capture", "film", "ink", "perf", "stress", "voices", "search"],
    )
    a.add_argument("--dest", default="out/listen")
    a.add_argument("--stage", default=None)
    arg = a.parse_args()
    w, h = arg.size.split("x")
    Path("out").mkdir(exist_ok=True)
    dst = Path(arg.dest)
    dst.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=Path("out").resolve()) as tmp:
        p = Path(tmp)
        catalog = provision(tmp, arg.stage)
        exe = p / "Plugins/studio" / ("worker.exe" if os.name == "nt" else "worker")
        seed(
            arg.source,
            p,
            arg.song,
            not arg.real,
            arg.mode in ("film", "search"),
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
                SIDEB_W=w,
                SIDEB_H=h,
            ),
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            cwd=p,
        )
        proc = psutil.Process(job.pid)
        samples = []
        try:
            while job.poll() is None:
                if time.monotonic() - start > 38:
                    raise TimeoutError()
                try:
                    c = proc.cpu_percent(interval=0.35) / psutil.cpu_count()
                    mem = proc.memory_full_info().uss / 1048576
                    samples.append((time.monotonic() - start, c, mem))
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
        data = [
            tuple(map(int, x.split(",")))
            for x in (p / "frames.csv").read_text().splitlines()
        ]
        for path in p.iterdir():
            if path.suffix in (".csv", ".png", ".mp4"):
                shutil.copy2(path, dst / path.name)
        if arg.mode == "perf":
            peak = [s for s in samples if 2.3 < s[0] < 6.8]
            before = [s for s in samples if 8.1 < s[0] < 9.45]
            frames = [(a, c) for a, c in data if 1_500_000 < a < 6_000_000]
            assert len(frames) > 16 and peak and before
            print(
                "playing mean % of machine / median USS MiB",
                round(statistics.mean(s[1] for s in peak), 3),
                round(statistics.median(s[2] for s in peak), 2),
            )
            print("paused mean %", round(statistics.mean(s[1] for s in before), 3))
            print(
                "updates per second",
                round(len(frames) / 4.5, 1),
                "view preparation median ms",
                statistics.median(c for _, c in frames) / 1000,
            )
        print("checked", arg.size, arg.mode, len(data), "view updates", flush=True)


if __name__ == "__main__":
    run()
