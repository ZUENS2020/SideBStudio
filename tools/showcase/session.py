"""Isolated, published Windows build and generated media only."""

import ctypes
import json
import os
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

import win32gui as g
import win32process as wp
from fixtures import ARTISTS, LIB, ROOT, TITLES

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from test_profile import provision

ctypes.windll.user32.SetProcessDPIAware()
STAGE = ROOT / "release" / "SideB"
DEFAULTS = ("lyrics", "translation", "javascript")


def launch(home, bench=False, *, spawn=None, plugins=DEFAULTS):
    shortcuts = home / "shortcuts.json"
    if not shortcuts.exists():
        shortcuts.write_text(json.dumps({"global": False, "media": False, "bindings": [""] * 18}))
    cat = provision(home, STAGE, plugins)
    files = [ROOT / "benchmark/Afterglow.mp3"] if bench else sorted(LIB.glob("*.mp3"))
    data = [
        {"path": str(f), "title": t, "artist": a, "album": t, "seconds": 100.0}
        for f, t, a in zip(files, TITLES, ARTISTS)
    ]
    settings = {
        "roots": [str(files[0].parent)],
        "queue": list(range(len(files))),
        "cursor": 0,
        "volume": 0.12 if bench else 0.0,
        "pos": 0.0,
    }
    db = sqlite3.connect(home / "library.sqlite")
    db.execute("create table kv(k text primary key,v text not null)")
    db.executemany(
        "insert into kv values (?,?)",
        [(k, json.dumps(v)) for k, v in [("tracks", data), ("session", settings)]],
    )
    db.commit()
    db.close()
    env = dict(
        os.environ, SIDEB_HOME=str(home), SIDEB_CATALOG=cat, SLINT_SCALE_FACTOR="1"
    )
    start = time.perf_counter()
    p = (spawn or subprocess.Popen)([str(STAGE / "SideB.exe")], cwd=STAGE, env=env)
    p.started = start
    return p


def window(p):
    for _ in range(1000):
        wins = []
        g.EnumWindows(
            lambda h, _, wins=wins: (
                wins.append(h)
                if wp.GetWindowThreadProcessId(h)[1] == p.pid
                and g.IsWindowVisible(h)
                and g.GetClientRect(h)[2] > 400
                else None
            ),
            None,
        )
        if wins:
            return max(wins, key=lambda h: g.GetClientRect(h)[2])
        if p.poll() != None:
            break
        time.sleep(0.008)
    raise RuntimeError("window missing")


def click(h, x, y):
    for msg in (512, 513, 514):
        g.PostMessage(h, msg, int(msg == 513), int(x) + (int(y) << 16))
        time.sleep(0.023)


def pixels(h):
    import win32ui

    _, _, w, v = g.GetClientRect(h)
    dc = g.GetWindowDC(h)
    base = win32ui.CreateDCFromHandle(dc)
    buf = base.CreateCompatibleDC()
    bits = win32ui.CreateBitmap()
    bits.CreateCompatibleBitmap(base, w, v)
    buf.SelectObject(bits)
    try:
        assert ctypes.windll.user32.PrintWindow(h, buf.GetSafeHdc(), 3)
        return bits.GetBitmapBits(True)
    finally:
        g.DeleteObject(bits.GetHandle())
        buf.DeleteDC()
        base.DeleteDC()
        g.ReleaseDC(h, dc)


def shot(h, name):
    from PIL import Image

    _, _, w, v = g.GetClientRect(h)
    Image.frombuffer("RGB", (w, v), pixels(h), "raw", "BGRX", 0, 1).save(ROOT / name)
