"""Windows normal local playback, one process tree at a time."""

import csv
import ctypes as c
import sys
import tempfile
import time
from pathlib import Path

import psutil
import win32con as wc
import win32gui as g
import win32pdh as pd
from session import ROOT, click, launch, window


def active(pid):
    from pycaw.pycaw import AudioUtilities

    return any(
        s.ProcessId in pid and s.State == 1 for s in AudioUtilities.GetAllSessions()
    )


def position(h):
    w, v = g.GetClientRect(h)[2:]
    x, y, r, b = g.GetWindowRect(h)
    g.SetWindowPos(
        h,
        0,
        110,
        60,
        1264 + r - x - w,
        792 + b - y - v,
        wc.SWP_NOACTIVATE | wc.SWP_NOZORDER,
    )
    time.sleep(0.35)
    assert g.GetClientRect(h)[2:] == (1264, 792), g.GetClientRect(h)


def nvml():
    try:
        n = c.WinDLL("nvml.dll")
        device = c.c_void_p()
        if n.nvmlInit_v2() or n.nvmlDeviceGetHandleByIndex_v2(0, c.byref(device)):
            return

        def watts():
            v = c.c_uint()
            if not n.nvmlDeviceGetPowerUsage(device, c.byref(v)):
                return round(v.value / 1000, 3)

        return watts
    except OSError:
        pass


power = nvml()


def counters(ids):
    q = pd.OpenQuery()
    result = {}
    paths = {"cpuW": [r"\Energy Meter(RAPL_Package0_PKG)\Power"]}
    for name, typ, metric in [
        ("gpu", "GPU Engine", "Utilization Percentage"),
        ("vram", "GPU Process Memory", "Dedicated Usage"),
        ("shared", "GPU Process Memory", "Shared Usage"),
    ]:
        paths[name] = [rf"\{typ}(pid_{pid}_*)\{metric}" for pid in ids]
    for k, patterns in paths.items():
        result[k] = []
        for pattern in patterns:
            try:
                for path in pd.ExpandCounterPath(pattern):
                    result[k].append((path, pd.AddCounter(q, path)))
            except pd.error as error:
                print("Counter unavailable", pattern, error, file=sys.stderr)
    pd.CollectQueryData(q)
    return q, result


def value(h):
    try:
        return pd.GetFormattedCounterValue(h, pd.PDH_FMT_DOUBLE)[1]
    except pd.error:
        return 0


def inspect_tree(p):
    rows = {}
    for child in [p, *p.children(recursive=True)]:
        try:
            with child.oneshot():
                m = child.memory_full_info()
                cpu = child.cpu_times()
                io = child.io_counters()
                rows[child.pid] = [
                    cpu.user + cpu.system,
                    io.read_bytes,
                    io.write_bytes,
                    m.uss,
                    m.rss,
                    m.private,
                    child.num_threads(),
                    child.num_handles(),
                ]
        except psutil.NoSuchProcess:
            pass
    return rows


columns = [
    "app",
    "run",
    "scene",
    "second",
    "width",
    "height",
    "foreground",
    "audio_active",
    "processes",
    "cpu_pct",
    "gpu_engine_pct",
    "gpu3d_pct",
    "uss_MiB",
    "rss_MiB",
    "commit_MiB",
    "dedicated_MiB",
    "shared_MiB",
    "read_KiBs",
    "write_KiBs",
    "cpu_package_W",
    "gpu_board_W",
    "system_cpu_pct",
    "threads",
    "handles",
]


def measure(p, h, name, run, scene, write):
    ids = inspect_tree(p)
    assert active(ids)
    q, ct = counters(ids)
    try:
        t0 = last = time.perf_counter()
        psutil.cpu_percent()
        for n in range(1, 21):
            time.sleep(max(0.001, t0 + n - time.perf_counter()))
            now = time.perf_counter()
            dt = now - last
            last = now
            pd.CollectQueryData(q)
            rows = inspect_tree(p)
            totals = [sum(a) for a in zip(*rows.values())]
            delta = [
                sum(max(0, v[i] - ids[k][i]) for k, v in rows.items() if k in ids) / dt
                for i in range(3)
            ]
            assert set(ids) == set(rows), "process tree changed; repeat stable playback"
            ids = rows
            summ = lambda k: sum(value(j) for _, j in ct[k])
            engines = {}
            for path, j in ct["gpu"]:
                key = path.split("_luid_")[-1].split(")")[0]
                engines[key] = engines.get(key, 0) + value(j)
            peak = max(engines.values(), default=0)
            gpu3d = max((v for k, v in engines.items() if k.endswith("_3D")), default=0)
            assert bool(g.IsIconic(h)) == (scene == "minimized")
            assert active(ids)
            size = (0, 0) if g.IsIconic(h) else g.GetClientRect(h)[2:]
            write(
                [
                    name,
                    run,
                    scene,
                    n,
                    *size,
                    int(g.GetForegroundWindow() == h),
                    1,
                    len(rows),
                    round(100 * delta[0] / psutil.cpu_count(), 4),
                    round(peak, 4),
                    round(gpu3d, 4),
                    *[
                        round(v / 1048576, 3)
                        for v in (*totals[3:6], summ("vram"), summ("shared"))
                    ],
                    round(delta[1] / 1024, 2),
                    round(delta[2] / 1024, 2),
                    round(summ("cpuW") / 1000, 3) if ct["cpuW"] else None,
                    power() if power else None,
                    psutil.cpu_percent(),
                    *totals[6:],
                ]
            )
    finally:
        pd.CloseQuery(q)


def trial(h, name):
    import win32process

    proc = psutil.Process(win32process.GetWindowThreadProcessId(h)[1])
    with open(
        ROOT / (name + ".csv"), "w", newline="", encoding="utf8", buffering=1
    ) as f:
        w = csv.writer(f)
        w.writerow(columns)
        for scene in ["lyrics", "minimized"]:
            if scene == "minimized":
                g.ShowWindow(h, wc.SW_MINIMIZE)
            time.sleep(3)
            print(name, scene, flush=True)
            measure(proc, h, name, 1, scene, w.writerow)


if __name__ == "__main__":
    if sys.argv[1] == "side":
        with tempfile.TemporaryDirectory() as d:
            player = launch(Path(d), True)
            try:
                h = window(player)
                time.sleep(2)
                position(h)
                click(h, 380, 735)
                time.sleep(1)
                click(h, 563, 727)
                time.sleep(2)
                from session import shot

                shot(h, "bench.png")
                trial(h, "Side B")
            finally:
                player.terminate()
                player.wait()
    else:
        trial(int(sys.argv[1]), sys.argv[2])
