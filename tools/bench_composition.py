"""Alternate two release binaries using isolated, offline Windows profiles.

The baseline and candidate see identical plugin bytes for zero, three and
53 plugins. Two more groups measure declarations on a dormant page and on
the visible home page, including toolbar and menu commands.
The readiness marker means the event loop is live, not a physical display flip.
"""
from __future__ import annotations

import argparse
import csv
from hashlib import sha256
import json
import os
from pathlib import Path
from math import ceil
from statistics import median
import subprocess
import tempfile
import time
from zipfile import ZipFile

import psutil

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "out/composition"
GROUPS = ("empty", "essential", "many", "declarative", "visible")
COLUMNS = ["startup_ms", "private_MiB", "working_MiB", "private_late_MiB",
           "working_late_MiB", "cpu_after_ready_ms", "children"]


def prepare(home: Path, folder: Path, group: str):
    root = home / "Plugins"
    root.mkdir(parents=True)
    if group == "empty":
        return
    for key in ("javascript", "lyrics", "translation"):
        with ZipFile(folder / (key + ".sbp")) as z:
            m = json.loads(z.read("plugin.json"))
            assert m["id"] == key and m["api"] == 2 and m["signature"]
            plugin = root / key
            plugin.mkdir()
            (plugin / "plugin.json").write_bytes(z.read("plugin.json"))
            for filename, digest in m["files"].items():
                assert filename == Path(filename).name
                raw = z.read(filename)
                assert sha256(raw).hexdigest() == digest
                (plugin / filename).write_bytes(raw)
    if group == "essential":
        return
    # Only the stress profile mounts its blocks on the initial page.
    for index in range(50):
        key = f"fixture-{index:02}"
        plugin = root / key
        plugin.mkdir()
        layout = dict(order=["custom", "content"], heading="歌曲", blocks=[
            dict(kind="text", col=0, row=0, span=12, label="曲目", bind="title")])
        manifest = dict(api=2, kind="js-ui", id=key, name=f"样例 {index}", version="1.0.0",
                        description="Offline composition probe", compatibility=dict(host=">=2.0.9"),
                        placements=[dict(target="page-songs", title="歌曲", id="songs", layout=layout)])
        if group in ("declarative", "visible"):
            layout.pop("heading")
            layout.update(order=["custom"], append=True)
            manifest.update(compatibility=dict(host=">=2.1.0"), declarative=True, files={})
            if group == "visible":
                manifest["placements"][0].update(target="page-home", id="start", title="主页")
                manifest["commands"] = [dict(id="show", title=f"查看歌曲 {index:02}",
                                              action="songs", surfaces=["sidebar", "track"])]
                layout["blocks"] = [
                    dict(kind="button", row=0, col=0, span=4, label=f"查看歌曲 {index:02}", action="command:show"),
                    dict(kind="art", row=0, col=4, span=2),
                    dict(kind="text", row=0, col=6, span=6, label="曲目", bind="title"),
                ]
        else:
            raw = b"return {};\n"
            (plugin / "main.js").write_bytes(raw)
            manifest.update(requires=["javascript"], files={"main.js": sha256(raw).hexdigest()})
        (plugin / "plugin.json").write_text(json.dumps(manifest, ensure_ascii=False), encoding="utf8")


def launch(exe: Path, home: Path, first_frame: bool):
    ready = home / "ready"
    ready.unlink(missing_ok=True)
    first = home / "first"
    first.unlink(missing_ok=True)
    for marker in ("loaded", "settled"):
        (home / marker).unlink(missing_ok=True)
    flags = ["--bench", "--demo"]
    env = dict(os.environ, SIDEB_HOME=str(home), SIDEB_CATALOG=str(home / "none.json"))
    if first_frame:
        flags.append("--view-test")
        env["SIDEB_PROBE"] = "startup"
    start = time.perf_counter()
    with subprocess.Popen([exe.resolve(), *flags], env=env,
                          creationflags=subprocess.CREATE_NO_WINDOW) as app:
        try:
            while not (first if first_frame else ready).exists():
                if app.poll() is not None or time.perf_counter() - start > 10:
                    raise RuntimeError(f"startup failed: {exe} {app.returncode}")
                time.sleep(.002)
            loop = time.perf_counter()
            p = psutil.Process(app.pid)
            def cpu():
                stats = p.cpu_times()
                return stats.user + stats.system
            cpu_0 = cpu()
            workers = 0
            samples = []
            # Both builds exit 2250 ms after u.show(). Allow for driver work
            # before the marker, using identical offsets in every configuration.
            for point in (.45, 1.05):
                time.sleep(max(0, loop + point - time.perf_counter()))
                try:
                    mem = p.memory_full_info()
                    samples.extend([mem.uss / 2**20, mem.rss / 2**20])
                    workers = max(workers, len(p.children()))
                except psutil.NoSuchProcess as exc:
                    elapsed = time.perf_counter() - start
                    raise RuntimeError(f"{home}: exit {app.poll()} at {elapsed:.3f}s, "
                                       f"ready {loop-start:.3f}s, sample +{point}s") from exc
            used = (cpu() - cpu_0) * 1000
            assert app.wait(timeout=7) == 0
            display = ready.read_text()
            assert all(x in display for x in ("2560", "1440", "fps=120", "flat=false")), display
            if first_frame:
                assert int((home / "loaded").read_text()) == 10_000
            assert workers == 0
            return [(loop-start)*1000, *samples, used, workers], display
        finally:
            if app.poll() is None:
                app.terminate()


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("baseline", type=Path)
    cli.add_argument("candidate", type=Path)
    cli.add_argument("--essentials", type=Path, default=ROOT.parent / "SideB-Essentials/Plugins")
    cli.add_argument("--runs", type=int, default=20)
    cli.add_argument("--first-frame", action="store_true",
                     help="Use view-tests builds and time the first complete GPU snapshot")
    cli.add_argument("--groups", nargs="+", choices=GROUPS, default=GROUPS)
    cli.add_argument("--prefix", default="bench")
    args = cli.parse_args()
    assert args.runs >= 1
    OUT.mkdir(parents=True, exist_ok=True)
    results = {}
    directory = Path(tempfile.mkdtemp(prefix=args.prefix+"-", dir=OUT))
    print(directory, flush=True)
    builds = {"baseline": args.baseline, "candidate": args.candidate}
    digests = {variant: sha256(path.read_bytes()).hexdigest() for variant, path in builds.items()}
    (directory / "builds.json").write_text(json.dumps(digests, indent=2), encoding="ascii")
    with (directory / "runs.csv").open("w", newline="") as f:
        writer = csv.writer(f)
        writer.writerow(["group", "variant", "round", *COLUMNS, "display"])
        for group in args.groups:
            variants = {"candidate": args.candidate}
            if group not in ("declarative", "visible"):
                variants["baseline"] = args.baseline
            samples = {k: [] for k in variants}
            for variant in variants:
                prepare(directory / group / variant, args.essentials, group)
            for n in range(args.runs+1):
                for variant in list(variants)[::1 if n % 2 == 0 else -1]:
                    row, display = launch(variants[variant], directory / group / variant, args.first_frame)
                    writer.writerow([group, variant, n, *row, display])
                    f.flush()
                    if n:
                        samples[variant].append(row)
            for variant, path in variants.items():
                assert sha256(path.read_bytes()).hexdigest() == digests[variant], "binary changed during test"
            results[group] = {}
            for variant, values in samples.items():
                record = {k: round(median(col), 3) for k, col in zip(COLUMNS, zip(*values))}
                times = sorted(v[0] for v in values)
                record.update(p95_ms=round(times[ceil(len(times) * .95)-1], 3), max_ms=round(times[-1], 3))
                results[group][variant] = record
                print(group, variant, record, flush=True)
            (directory / "summary.json").write_text(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
