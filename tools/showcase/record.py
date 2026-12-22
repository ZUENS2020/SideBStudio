"""Record the unmodified Side B Windows client in a disposable profile.

Only the staged release, generated After Hours library and temporary profile
are used. PrintWindow captures the client at its actual size, without overlays.
"""

from __future__ import annotations

import argparse
import subprocess
import tempfile
import time
from pathlib import Path

from qhd import provision_extras

WIDTH, HEIGHT = 1440, 900
FPS = 30


class Recorder:
    def __init__(self, session, hwnd, output):
        self.session = session
        self.hwnd = hwnd
        self.output = output

    def size(self):
        return self.session.g.GetClientRect(self.hwnd)[2:]

    def resize(self, w, h):
        g = self.session.g
        x, y, right, bottom = g.GetWindowRect(self.hwnd)
        old_w, old_h = self.size()
        # HWND_BOTTOM, SWP_NOACTIVATE. Only the demo client is captured.
        g.SetWindowPos(self.hwnd, 1, x, y, w + right - x - old_w, h + bottom - y - old_h, 16)
        time.sleep(0.8)
        assert self.size() == (w, h)

    def point(self, x, y, *, click=True):
        # Post the events together so clicking never blocks the capture loop.
        w, h = self.size()
        assert 0 <= x < w and 0 <= y < h
        for msg in (512, 513, 514) if click else (512,):
            self.session.g.PostMessage(self.hwnd, msg, int(msg == 513), x + (y << 16))

    def input_args(self):
        w, h = self.size()
        return [
            "ffmpeg",
            "-nostdin",
            "-v",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-s",
            f"{w}x{h}",
            "-r",
            str(FPS),
            "-i",
            "pipe:0",
            "-an",
        ]

    def still(self, name):
        path = self.output / f"{name}.png"
        args = [*self.input_args(), "-frames:v", "1", "-pix_fmt", "rgb24", str(path)]
        data = self.session.pixels(self.hwnd)
        if max(data[0::1024]) - min(data[0::1024]) < 15:
            raise RuntimeError("Blank capture. Run from a composited Windows desktop.")
        subprocess.run(args, input=data, check=True)
        print(name, self.size(), flush=True)

    def film(self, name, seconds, events):
        """Keep presentation time even if PrintWindow misses a deadline."""
        path = self.output / f"{name}.mkv"
        size = self.size()
        args = [
            *self.input_args(),
            "-c:v",
            "libx264rgb",
            "-crf",
            "0",
            "-preset",
            "ultrafast",
            "-threads",
            "4",
            "-pix_fmt",
            "bgr0",
            str(path),
        ]
        total = round(seconds * FPS)
        actions = iter(events)
        event = next(actions, None)
        frames = captures = 0
        with subprocess.Popen(args, stdin=subprocess.PIPE) as encoder:
            start = time.perf_counter()
            try:
                while frames < total:
                    time.sleep(max(0, start + frames / FPS - time.perf_counter()))
                    elapsed = time.perf_counter() - start
                    while event and event[0] <= elapsed:
                        event[1]()
                        event = next(actions, None)
                    assert self.size() == size, "window resized during recording"
                    data = self.session.pixels(self.hwnd)
                    captures += 1
                    until = min(total, 1 + int(elapsed * FPS))
                    while frames < until:
                        encoder.stdin.write(data)
                        frames += 1
            finally:
                encoder.stdin.close()
            if encoder.wait() or event:
                raise RuntimeError(f"incomplete recording: {name}")
        print(name, size, f"{captures}/{total} client captures", flush=True)


def player(r):
    left = (WIDTH + 238 - 720) // 2
    play = (left + 93, HEIGHT - 47)
    cover = (left + 266, HEIGHT - 54)
    queue = (WIDTH - 80, HEIGHT - 34)
    r.point(*play)
    time.sleep(0.45)
    r.point(720, 90, click=False)
    time.sleep(0.65)
    r.still("home")
    r.film(
        "playback",
        6.2,
        [
            (0.53, lambda: r.point(*cover)),
            (1.0, lambda: r.point(680, 400, click=False)),
            (4.75, lambda: r.point(108, 30, click=False)),
            (5.1, lambda: r.point(108, 30)),
            (5.55, lambda: r.point(720, 90, click=False)),
        ],
    )
    r.point(*cover)
    time.sleep(1.1)
    r.point(680, 400, click=False)
    time.sleep(1.05)
    r.still("lyrics")
    r.point(*queue, click=False)
    time.sleep(0.4)
    r.point(*queue)
    time.sleep(1.1)
    r.still("up-next")
    r.point(*queue)
    time.sleep(1)
    r.point(680, 400, click=False)
    time.sleep(0.8)
    r.film(
        "switch",
        5.4,
        [
            (0.6, lambda: r.point(451, 686)),
            (1.0, lambda: r.point(680, 400, click=False)),
            (2.35, lambda: r.point(451, 686)),
            (2.75, lambda: r.point(680, 400, click=False)),
            (4.1, lambda: r.point(451, 686)),
            (4.5, lambda: r.point(680, 400, click=False)),
        ],
    )
    r.point(195, 30, click=False)
    time.sleep(0.35)
    r.point(195, 30)
    time.sleep(1.1)
    assert r.size()[0] < 750, "mini player did not open"
    r.point(104, 17, click=False)
    time.sleep(0.3)
    r.still("mini")


def market(r):
    # Only read the public catalog. Never install or grant permissions.
    r.point(65, HEIGHT - 33)
    time.sleep(0.7)
    r.point(69, 332)
    time.sleep(0.9)
    r.still("installed")
    r.point(1190, 47)
    time.sleep(5)
    r.still("market")
    r.point(625, 391)  # Lyrics source (the catalog order can change)
    time.sleep(0.8)
    r.still("plugin")


def extensions(r, home):
    r.point(572, 853)
    time.sleep(1)
    r.point(720, 90, click=False)
    time.sleep(0.6)
    r.still("extensions")
    theme = home / "Plugins/night-mode/disabled"
    r.film("theme", 5.2, [(1, theme.touch), (3.5, theme.unlink)])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("scene", choices=["player", "market", "extensions"])
    parser.add_argument("--extras", type=Path)
    args = parser.parse_args()
    import session as s

    s.STAGE = args.stage.resolve()
    assert len(list(s.LIB.glob("*.mp3"))) == 12
    args.output.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        if args.scene == "extensions":
            if not args.extras:
                parser.error("extensions requires the four declarative packages in --extras")
            provision_extras(home, args.extras)

        # The Windows compositor only provides PrintWindow frames on an active desktop.
        def spawn(cmd, **kwargs):
            info = subprocess.STARTUPINFO()
            info.dwFlags = subprocess.STARTF_USESHOWWINDOW
            info.wShowWindow = 4  # SW_SHOWNOACTIVATE
            return subprocess.Popen(cmd, startupinfo=info, **kwargs)

        app = s.launch(home, spawn=spawn)
        try:
            r = Recorder(s, s.window(app), args.output)
            time.sleep(1.5)
            r.resize(WIDTH, HEIGHT)
            if args.scene == "extensions":
                extensions(r, home)
            elif args.scene == "market":
                market(r)
            else:
                player(r)
        finally:
            if app.poll() is None:
                app.terminate()
                app.wait(8)


if __name__ == "__main__":
    main()
