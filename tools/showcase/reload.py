"""Exercise dependency changes during real playback on a private Windows desktop.

Uses the ordinary binary. Only the temporary profile gets edits. The only
process input is a mouse event sent to the child window, never the desktop.
"""
import argparse
import hashlib
import json
from pathlib import Path
import sqlite3
import tempfile
import time
from zipfile import ZipFile

from qhd import HEIGHT, WIDTH, control_centers, desktop, launch_isolated


def put(folder, manifest):
    folder.mkdir(parents=True, exist_ok=True)
    staging = folder / "plugin.tmp"
    staging.write_text(json.dumps(manifest, ensure_ascii=False), encoding="utf8")
    staging.replace(folder / "plugin.json")


def install(home, theme):
    with ZipFile(theme) as archive:
        assert archive.namelist() == ["plugin.json"] and archive.infolist()[0].file_size <= 131072
        palette = json.loads(archive.read("plugin.json"))
    assert palette["id"] == "night-mode" and palette["declarative"] and not palette["files"]
    put(home / "Plugins/night-mode", palette)
    button = dict(
        api=2, id="qa-cycle", name="播放顺序", description="Playback integration test",
        kind="js-ui", version="1.0.0", compatibility=dict(host=">=2.1.0"), files={},
        declarative=True, depends={"night-mode": "^1.0.0"}, conflicts={"qa-rival": "^1.0.0"},
        commands=[dict(id="cycle", title="切换顺序", action="mode", when="playing")],
        placements=[dict(
            id="row", target="page-home", title="测试",
            layout=dict(append=True, order=["custom"], blocks=[
                dict(kind="button", row=0, col=0, span=12, action="command:cycle", label="切换顺序")
            ]),
        )],
    )
    put(home / "Plugins/qa-cycle", button)
    (home / "shortcuts.json").write_text(json.dumps({"global": False, "media": False, "bindings": [""] * 18}))
    return palette


def exercise(s, app, home, palette):
    h = s.window(app)
    time.sleep(1.5)
    w, v = s.g.GetClientRect(h)[2:]
    x, y, r, b = s.g.GetWindowRect(h)
    s.g.SetWindowPos(h, 0, 0, 0, WIDTH + r - x - w, HEIGHT + b - y - v, 20)
    time.sleep(.7)
    assert s.g.GetClientRect(h)[2:] == (WIDTH, HEIGHT)
    theme = home / "Plugins/night-mode"
    rival = home / "Plugins/qa-rival"
    play, _ = control_centers("2.1")
    started = time.monotonic()
    s.click(h, *play)
    time.sleep(1.2)
    log = []
    db = sqlite3.connect((home / "library.sqlite").as_uri()+"?mode=ro", uri=True)

    def state():
        return json.loads(db.execute("select v from kv where k='session'").fetchone()[0])

    def probe(step, active):
        time.sleep(1.0)  # watcher coalescing and native layout transition
        assert app.poll() is None
        before = state()
        # At 2K this row falls in a section gap when the command is removed.
        s.click(h, WIDTH // 2, 612)
        time.sleep(.23)
        after = state()
        current = after.get("mode", 0)
        expected = (before.get("mode", 0) + int(active)) % 4
        row = dict(step=step, mode=current, expected=expected,
                   position=after.get("pos", 0), elapsed=round(time.monotonic()-started, 3))
        log.append(row)
        print(row, flush=True)
        assert current == expected, step
        assert after.get("cursor", 0) == 0 and after["queue"] == list(range(12)), step
        if active:
            assert abs(row["position"] - row["elapsed"]) < 1, step

    try:
        probe("initial", True)
        (theme / "disabled").touch()
        probe("disabled", False)
        (theme / "disabled").unlink()
        probe("enabled", True)
        put(theme, dict(palette, version="2.0.0"))
        probe("incompatible", False)
        put(theme, dict(palette, version="1.1.0"))
        probe("compatible", True)
        put(rival, dict(palette, id="qa-rival", name="Rival"))
        probe("conflict", False)
        (rival / "disabled").touch()
        probe("resolved", True)
        s.click(h, *play)
        elapsed = time.monotonic() - started
        time.sleep(.25)
        final = state()
        assert abs(final["pos"]-elapsed) < .65 and final["cursor"] == 0
        return dict(checks=log, elapsed=elapsed, saved=final["pos"])
    finally:
        db.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path)
    parser.add_argument("theme", type=Path)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    target = desktop()
    import session as s
    s.STAGE = args.stage.resolve()
    assert len(list(s.LIB.glob("*.mp3"))) == 12

    with tempfile.TemporaryDirectory() as temp:
        home = Path(temp)
        palette = install(home, args.theme)
        app = launch_isolated(s, home, target)
        try:
            result = exercise(s, app, home, palette)
        finally:
            if app.is_running():
                app.terminate()
                app.wait(8)
        result["build"] = hashlib.sha256((s.STAGE / "SideB.exe").read_bytes()).hexdigest()
        args.report.write_text(json.dumps(result, indent=2), encoding="utf8")


if __name__ == "__main__":
    main()
