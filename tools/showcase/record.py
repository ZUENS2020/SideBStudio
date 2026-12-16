"""Capture only the isolated app. Mix our original track into the recording offline."""

import subprocess
import tempfile
import time
from pathlib import Path

from session import ROOT, click, g, launch, pixels, shot, window


def capture(h, path, seconds, events):
    size = g.GetClientRect(h)[2:]
    print(path, size, flush=True)
    enc = subprocess.Popen(
        [
            "ffmpeg",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-s",
            f"{size[0]}x{size[1]}",
            "-r",
            "30",
            "-i",
            "-",
            "-an",
            "-pix_fmt",
            "yuv420p",
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-crf",
            "14",
            ROOT / path,
        ],
        stdin=-1,
    )
    try:
        start = time.perf_counter()
        count = 0
        while count < seconds * 30:
            time.sleep(max(0, start + count / 30 - time.perf_counter()))
            t = time.perf_counter() - start
            while events and events[0][0] <= t:
                _, x, y = events.pop(0)
                click(h, x, y)
            assert g.GetClientRect(h)[2:] == size
            frame = pixels(h)
            while count <= int(t * 30) and count < seconds * 30:
                enc.stdin.write(frame)
                count += 1
    finally:
        enc.stdin.close()
        assert enc.wait() == 0


with tempfile.TemporaryDirectory() as d:
    p = launch(Path(d))
    try:
        h = window(p)
        time.sleep(2)
        shot(h, "library.png")
        capture(
            h,
            "main.mp4",
            17,
            [(1.5, 380, 700), (3.3, 563, 693), (11, 1100, 723), (14, 1100, 723)],
        )
        shot(h, "playing.png")
        click(h, 195, 30)
        time.sleep(0.9)
        shot(h, "compact.png")
        capture(h, "compact.mp4", 5, [])
    finally:
        p.terminate()
        p.wait()
