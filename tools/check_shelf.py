"""Measure layout continuity from the rendered resize probe, including interrupted animations."""
import csv
import json
from pathlib import Path
import subprocess
import sys

import numpy as np


def left_edges(frame, top, width):
    # Find tall regions of non-white pixels through the middle of each cover.
    # Exclude the navigation column, playback bar and padded video margins.
    band = frame[top:top+65]
    active = np.mean(np.min(band, axis=-1) < 242, axis=0) > 0.5
    active[:230] = False
    active[width:] = False
    edges = np.diff(np.pad(active.astype(int), 1))
    starts = np.where(edges == 1)[0]
    ends = np.where(edges == -1)[0]
    # A newly fading-in card can briefly form several small color islands.
    # Only compare complete silhouettes, including all pre-existing columns.
    size = 205 if top == 155 else 160
    return [int(x) for x, w in zip(starts, ends - starts) if abs(w - size) <= 5]


def check(directory: Path):
    with (directory / "resize.csv").open() as file:
        samples = list(csv.DictReader(file))
    assert len(samples) == 168
    assert {row["cover"] for row in samples} == {"205"}
    assert {row["tile"] for row in samples} == {"160"}
    assert {row["columns"] for row in samples} == {"5", "6", "7"}
    assert {row["picks"] for row in samples} == {"4", "5"}
    frames = []
    shape = (876, 1540, 3)
    command = ["ffmpeg", "-v", "error", "-i", str(directory / "resize.mp4"),
               "-pix_fmt", "rgb24", "-f", "rawvideo", "-"]
    with subprocess.Popen(command, stdout=subprocess.PIPE) as decoder:
        for row in samples:
            rgb = np.frombuffer(decoder.stdout.read(int(np.prod(shape))), dtype=np.uint8).reshape(shape)
            width = int(row["width"])
            frames.append((width, left_edges(rgb, 155, width), left_edges(rgb, 485, width)))
        assert decoder.stdout.read() == b""
        assert decoder.wait() == 0
    jumps = []
    max_step = [0, 0]
    for i, (a, b) in enumerate(zip(frames, frames[1:])):
        # Crossing the density breakpoint cannot move any shared column
        # faster than the edge of the window, allowing 2 px for rounding.
        limit = abs(b[0] - a[0]) + 2
        for j, count in enumerate((4, 5)):
            left, right = a[1+j], b[1+j]
            assert min(len(left), len(right)) >= count, (i, left, right)
            step = max(abs(x-y) for x, y in zip(left, right))
            max_step[j] = max(max_step[j], step)
            if step > limit:
                jumps.append((i, j, step, limit))
    # H.264 chroma interpolation can shift the measured edge by one pixel.
    assert frames[0][0] == frames[-1][0]
    drift = max(abs(x-y) for a, b in zip(frames[0][1:], frames[-1][1:])
                for x, y in zip(a, b, strict=True))
    assert drift <= 1, (frames[0], frames[-1])
    report = dict(frames=len(samples), max_step=max_step, endpoint_drift=drift, jumps=jumps)
    (directory / "continuity.json").write_text(json.dumps(report, indent=2))
    print(report)
    if jumps:
        raise SystemExit("Cover movement exceeded the viewport delta")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
