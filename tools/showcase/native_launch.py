"""Alternate two SideB.exe builds using the normal window, tray and a local library.

Use two stages with identical libraries and signed basic plugins. Each launch has
a fresh copy of the 12-track session. Reuse only the ANGLE cache of its own
build. Visibility and WM_NULL responsiveness are independent of GPU readback.
"""

import argparse
import csv
import hashlib
import json
import tempfile
import time
from pathlib import Path
from statistics import median

from qhd import (
    HEIGHT,
    WIDTH,
    desktop,
    launch_isolated,
    private_working_set,
    provision_extras,
)

MANIFESTS = ("javascript", "lyrics", "translation")
CACHE = "startup-gpu-v1.bin"


def sample(s, target, stage, shader_cache, *, plugins=None, extras=None):
    s.STAGE = stage
    with tempfile.TemporaryDirectory() as tmp:
        home = Path(tmp)
        if shader_cache:
            (home / CACHE).write_bytes(shader_cache)
        if extras:
            provision_extras(home, extras)
        app = launch_isolated(s, home, target, plugins=plugins)

        def elapsed():
            return round(1000 * (time.perf_counter() - app.started), 3)

        try:
            spawned = elapsed()
            window = s.window(app)
            visible = elapsed()
            s.g.SendMessageTimeout(window, 0, 0, 0, 2, 5000)
            responsive = elapsed()
            cpu = app.cpu_times()
            w, h = s.g.GetClientRect(window)[2:]
            x, y, r, b = s.g.GetWindowRect(window)
            s.g.SetWindowPos(window, 0, 0, 0, WIDTH+r-x-w, HEIGHT+b-y-h, 20)
            s.g.SendMessageTimeout(window, 0, 0, 0, 2, 5000)
            assert s.g.GetClientRect(window)[2:] == (WIDTH, HEIGHT)
            resized = elapsed()
            time.sleep(1.5)
            assert app.is_running() and not app.children()
            assert any(Path(i.path).name.lower() == "libglesv2.dll" for i in app.memory_maps())
            expected = set(s.DEFAULTS if plugins is None else plugins)
            if extras:
                expected.update(p.stem for p in extras.glob('*.sbp'))
            assert expected == {p.parent.name for p in home.glob('Plugins/*/plugin.json')}
            result = {
                "spawn": spawned,
                "visible": visible,
                "responsive": responsive,
                "qhd": resized,
                "cpu_ms": (cpu.user + cpu.system) * 1000,
                "private_MiB": private_working_set(app.pid) / 2**20,
            }
            return result, (home / CACHE).read_bytes()
        finally:
            if app.is_running():
                app.terminate()
                app.wait(10)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("baseline", type=Path)
    cli.add_argument("candidate", type=Path)
    cli.add_argument("output", type=Path)
    cli.add_argument("--runs", type=int, default=20)
    args = cli.parse_args()
    if args.runs < 2 or args.runs % 2:
        cli.error("--runs must be even and at least 2")
    target = desktop()
    import session as s

    stages = {"baseline": args.baseline.resolve(), "candidate": args.candidate.resolve()}
    assert len(list(s.LIB.glob("*.mp3"))) == 12
    for name in ("libEGL.dll", "libGLESv2.dll", *(f"Plugins/{k}.sbp" for k in MANIFESTS)):
        assert len({(stage / name).read_bytes() for stage in stages.values()}) == 1
    builds = {k: hashlib.sha256((stage / "SideB.exe").read_bytes()).hexdigest() for k, stage in stages.items()}
    args.output.mkdir(parents=True, exist_ok=False)
    (args.output / "builds.json").write_text(json.dumps(builds, indent=2))
    shaders = dict.fromkeys(stages)
    rows = []
    with (args.output / "runs.csv").open("w", newline="") as f:
        for i in range(args.runs + 1):
            for version in (reversed(stages) if i % 2 else stages):
                data, shaders[version] = sample(s, target, stages[version], shaders[version])
                record = dict(variant=version, run=i, **data)
                if not rows:
                    writer = csv.DictWriter(f, fieldnames=record)
                    writer.writeheader()
                writer.writerow(record)
                f.flush()
                rows.append(record)
    for key in data:
        print(key, {v: round(median(r[key] for r in rows if r["variant"] == v and r["run"]), 3)
                    for v in stages})


if __name__ == "__main__":
    main()
