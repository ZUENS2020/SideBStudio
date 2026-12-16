"""Capture the presented frames during a diagonal resize, including transient frames.

Run on Windows at 100% with FFmpeg gfxcapture and NVENC available.
Only the isolated showcase window is recorded, without audio.
"""

import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np
import session


def record(hwnd, dest):
    def resize(dx):
        session.g.SetWindowPos(
            hwnd, 0, 112, 100, 1306 + dx, 825 + round(dx * 0.72), 20
        )

    resize(0)
    time.sleep(1)
    source = (
        f"gfxcapture=hwnd={hwnd}:width=1920:height=1200:resize_mode=crop:"
        "max_framerate=60:capture_cursor=0,hwdownload,format=bgra,format=nv12"
    )
    capture = subprocess.Popen([
        "ffmpeg", "-v", "error", "-y", "-filter_complex", source,
        "-t", "3.3", "-an", "-c:v", "h264_nvenc", "-preset", "p3",
        "-cq", "16", "-fps_mode", "vfr", str(dest),
    ])
    try:
        time.sleep(0.8)
        for _ in range(3):
            for dx in [*range(0, 420, 9), *range(420, 0, -9)]:
                resize(dx)
                time.sleep(0.012)
        resize(0)
        assert capture.wait(timeout=5) == 0
    finally:
        if capture.poll() is None:
            capture.terminate()
            capture.wait()


def measure(dest):
    # The fixture keeps the sidebar at its upper width bound. Restrict
    # vertical assertions to widths below the six-card growth breakpoint.
    cmd = [
        "ffmpeg", "-v", "error", "-i", str(dest), "-vf", "crop=1840:1180:0:0",
        "-fps_mode", "passthrough", "-pix_fmt", "gray", "-f", "rawvideo", "-",
    ]
    rows = []
    with subprocess.Popen(cmd, stdout=subprocess.PIPE) as decoder:
        while raw := decoder.stdout.read(1840 * 1180):
            frame = np.frombuffer(raw, np.uint8).reshape(1180, 1840)
            height = np.flatnonzero(frame[:, 95] > 100)[-1] + 1
            width = np.flatnonzero(frame[51] > 100)[-1] + 1
            if width > 1600:
                continue

            def text(x, y, w, h):
                return np.flatnonzero(frame[y:y+h, x:x+w].min(1) < 90)[0] + y

            def card(y):
                return np.flatnonzero(frame[y:y+60, 290:415].mean(1) < 240)[0] + y

            # Track the artwork in the floating player relative to the
            # moving bottom edge. Its controls can change contrast with art.
            x = round((width + 238) / 2) - 219
            if not rows:
                template = frame[height-76:height-40, x:x+36].copy()
            area = frame[height-118:height-8, x-42:x+80]
            patches = np.lib.stride_tricks.sliding_window_view(area, (36, 36))
            error = np.square(
                patches[:, :, ::5, ::5].astype(float) - template[::5, ::5]
            ).mean((2, 3))
            dy, dx = np.unravel_index(error.argmin(), error.shape)
            rows.append([
                text(260, 15, 95, 55), text(45, 182, 85, 48),
                card(117), card(400), dy - 42, dx - 42,
            ])
        assert decoder.wait() == 0
    assert len(rows) > 60
    drift = abs(np.array(rows) - rows[0])
    print(f"{len(rows)} frames, title/sidebar/featured/recent/dock y/x")
    print("Maximum offset in pixels", drift.max(axis=0))
    print("95th percentile", np.percentile(drift, 95, axis=0))
    assert drift[:, :4].max() <= 1


if __name__ == "__main__":
    session.STAGE = Path(sys.argv[1]).resolve()
    output = Path(sys.argv[2]).resolve()
    with tempfile.TemporaryDirectory() as temp:
        player = session.launch(Path(temp))
        try:
            record(session.window(player), output)
        finally:
            player.terminate()
            player.wait()
    measure(output)
