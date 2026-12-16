"""Measure a real Side B home window with the showcase library on Windows."""

import itertools
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
import session


def check():
    if len(sys.argv) > 1:
        session.STAGE = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as temp:
        player = session.launch(Path(temp))
        try:
            measure(session.window(player))
        finally:
            player.terminate()
            player.wait()


def measure(hwnd):
    gui = session.g
    time.sleep(2)
    # Cross 5 -> 6 recent albums, then hover on either side of the
    # breakpoint. An already admitted cover must stay in the sixth slot.
    for w in (1300, 1352, *([1346, 1351] * 6)):
        gui.SetWindowPos(hwnd, 0, 100, 60, w, 758, 20)
        time.sleep(0.48 if w in (1300, 1352) else 0.045)
        image = np.frombuffer(session.pixels(hwnd), np.uint8).reshape(758, w, 4)
        slot = image[475:570, 1190:1280, :3]
        if w == 1300:
            assert slot.mean() > 248
        elif w == 1352:
            cover = slot.copy()
            assert cover.mean() < 240
        else:
            assert np.abs(slot.astype(float) - cover).mean() < 2
    print("Sixth cover stayed visible during 12 breakpoint reversals")
    widths = list(range(970, 1551, 10))
    bottoms = []
    for w in widths + widths[::-1]:
        gui.SetWindowPos(hwnd, 0, 100, 60, w, 758, 20)
        time.sleep(0.023)
        assert gui.GetClientRect(hwnd)[2:] == (w, 758)
        # Find the first continuous paper strip below the first featured card.
        image = np.frombuffer(session.pixels(hwnd), np.uint8).reshape(758, w, 4)
        col = min(238, max(197, round(w * 0.19))) + 31
        strip = image[300:605, col + 7 : col + 76, :3]
        paper = (strip.min(2) > 245).mean(1) > 0.97
        candidates = np.flatnonzero(
            np.convolve(paper.astype(int), np.ones(8), mode="valid") == 8
        )
        assert len(candidates), f"Missing paper strip at {w}px"
        bottoms.append(int(candidates[0]) + 300)
    # At these widths the first card occupies 205 logical pixels on both axes.
    assert all(abs(y - 132 - 205) <= 1 for y in bottoms), bottoms
    jump = max(abs(b - a) for a, b in itertools.pairwise(bottoms))
    print(f"{len(bottoms)} samples, maximum vertical step {jump}px")
    assert jump <= 1, bottoms
    lights = []
    for i in [*range(50), *range(48, -1, -1)]:
        w, height = 950 + 10 * i, 623 + 5 * i
        gui.SetWindowPos(hwnd, 0, 1650 - w, 940 - height, w, height, 20)
        time.sleep(0.023)
        assert gui.GetWindowRect(hwnd)[2:] == (1650, 940)
        image = np.frombuffer(session.pixels(hwnd), np.uint8).reshape(height, w, 4)
        y, x = np.where((image[:55, :80, 2] > 235) & (image[:55, :80, 1] < 120))
        assert len(x)
        lights.append((x.min(), y.min()))
    assert max(np.ptp(lights, axis=0)) <= 1
    print(f"{len(lights)} samples, right and bottom edges stayed fixed")


if __name__ == "__main__":
    check()
