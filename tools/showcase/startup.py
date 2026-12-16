"""Warm relaunch to four recognizable covers. Uses a prepopulated 12-song profile."""

import csv
import tempfile
import time
from pathlib import Path

import numpy as np
from session import ROOT, g, launch, pixels, window


def sample(h):
    assert g.GetClientRect(h)[2:] == (1180, 758)
    img = np.frombuffer(pixels(h), np.uint8).reshape(758, 1180, 4)
    return np.stack(
        [img[155:320:6, x + 10 : x + 190 : 6, :3] for x in [255, 480, 705, 930]]
    ).astype(float)


with (ROOT / "startup.csv").open("w", newline="") as file:
    writer = csv.writer(file)
    writer.writerow(["run", "four_covers_ms"])
    for i in range(8):
        with tempfile.TemporaryDirectory() as d:
            p = launch(Path(d))
            try:
                h = window(p)
                if i == 0:
                    time.sleep(2)
                    ref = sample(h)
                    assert ref.std() > 30
                else:
                    while not (abs(sample(h) - ref).mean(axis=(1, 2, 3)) < 10).all():
                        assert time.perf_counter() - p.started < 8
                        time.sleep(0.008)
                    writer.writerow(
                        [i, round(1000 * (time.perf_counter() - p.started), 1)]
                    )
            finally:
                p.terminate()
                p.wait()
            time.sleep(0.45)
