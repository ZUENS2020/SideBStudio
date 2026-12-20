"""Measure a Windows build at 2560x1440 on an inactive desktop."""
import argparse
import csv
import ctypes
import hashlib
import json
import os
import re
import statistics
import tempfile
import time
from pathlib import Path

import psutil
import win32con
import win32process

WIDTH, HEIGHT = 2560, 1440


class MemoryCountersEx2(ctypes.Structure):
    _fields_ = [("cb", ctypes.c_uint32), ("PageFaultCount", ctypes.c_uint32)] + [
        (field, ctypes.c_size_t) for field in (
            "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage",
            "QuotaPagedPoolUsage", "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage",
            "PagefileUsage", "PeakPagefileUsage", "PrivateUsage", "PrivateWorkingSetSize",
            "SharedCommitUsage",
        )
    ]


def private_working_set(pid):
    # PROCESS_MEMORY_COUNTERS_EX2, Windows 11 22H2 and later.
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.restype = ctypes.c_void_p
    handle = ctypes.c_void_p(kernel.OpenProcess(0x410, False, pid))
    if not handle:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        info = MemoryCountersEx2()
        info.cb = ctypes.sizeof(info)
        if not kernel.K32GetProcessMemoryInfo(handle, ctypes.byref(info), info.cb):
            raise ctypes.WinError(ctypes.get_last_error())
        if not info.PrivateWorkingSetSize:
            raise RuntimeError("PrivateWorkingSetSize unavailable")
        return info.PrivateWorkingSetSize
    finally:
        kernel.CloseHandle(handle)


def desktop():
    # Bind this thread before loading any windowing or audio helpers.
    user = ctypes.WinDLL("user32", use_last_error=True)
    user.CreateDesktopW.restype = ctypes.c_void_p
    name = f"SideBMeasure{os.getpid()}"
    handle = user.CreateDesktopW(name, None, None, 0, 0x1FF, None)
    if not handle or not user.SetThreadDesktop(ctypes.c_void_p(handle)):
        raise ctypes.WinError(ctypes.get_last_error())
    # The process owns the desktop until exit. Never call SwitchDesktop.
    return "winsta0\\" + name


def provision_extras(home, folder):
    """Only local declarative samples. session.launch installs the signed defaults."""
    from zipfile import ZipFile
    extras = sorted(folder.glob("*.sbp"))
    assert extras
    for path in extras:
        with ZipFile(path) as z:
            assert z.namelist() == ["plugin.json"] and z.infolist()[0].file_size <= 131072
            raw = z.read("plugin.json")
            meta = json.loads(raw)
            assert meta["declarative"] and not meta["files"] and re.fullmatch(r"[a-z][a-z0-9-]{0,63}", meta["id"])
            target = home / "Plugins" / meta["id"]
            target.mkdir(parents=True)
            (target / "plugin.json").write_bytes(raw)
    print("Additional plugins:", [p.stem for p in extras])


def control_centers(layout):
    """Keep the measurements identical across releases with different docks."""
    if layout == "2.0.9":
        left = (WIDTH + 224 - 846) // 2
        return (left + 101, HEIGHT - 58), (left + 285, HEIGHT - 65)
    left = (WIDTH + 238 - 720) // 2
    return (left + 93, HEIGHT - 47), (left + 266, HEIGHT - 54)


def launch_isolated(session, home, target, log=None, *, plugins=None):
    """Pass the private desktop explicitly to CreateProcess, including a clean profile."""
    import msvcrt
    import subprocess

    class Isolated(psutil.Process):
        def poll(self):
            return None if self.is_running() else 1

    def spawn(cmd, cwd, env):
        si = win32process.STARTUPINFO()
        si.lpDesktop = target
        if log is not None:
            si.dwFlags = subprocess.STARTF_USESTDHANDLES
            si.hStdOutput = si.hStdError = msvcrt.get_osfhandle(log.fileno())
            si.hStdInput = 0
            env["SLINT_DEBUG_PERFORMANCE"] = "refresh_lazy,console"
            os.set_handle_inheritable(si.hStdError, True)
        try:
            process, thread, pid, _ = win32process.CreateProcess(
                cmd[0], subprocess.list2cmdline(cmd), None, None, log is not None,
                subprocess.CREATE_NO_WINDOW, env, str(cwd), si
            )
            thread.Close()
            process.Close()
        finally:
            if log is not None:
                os.set_handle_inheritable(si.hStdError, False)
        return Isolated(pid)

    return session.launch(home, spawn=spawn, plugins=session.DEFAULTS if plugins is None else plugins)


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path, help="SideB.exe, ANGLE DLLs and verified Plugins/*.sbp")
    parser.add_argument("output", type=Path)
    parser.add_argument("--check", action="store_true", help="Fail on a sample >= 80 MiB or sustained rendering below 120 FPS")
    parser.add_argument("--check-private", action="store_true",
                        help="Check private WS: steady median <60, return peak <80, all <100 MiB")
    parser.add_argument("--verify-audio", action="store_true",
                        help="Check this process's Windows audio session after each phase")
    parser.add_argument("--layout", choices=("2.0.9", "2.1", "2.2"), default="2.2",
                        help="Pick the playback bar geometry for the executable under test")
    parser.add_argument("--extras", type=Path, help="Additional local data-only .sbp packages")
    parser.add_argument("--wall", action="store_true",
                        help="Open the cover wall for 12 s during playback, then return to Home")
    parser.add_argument("--transitions", action="store_true",
                        help="Repeat three 18 s play and 7 s return cycles in one process")
    parser.add_argument("--fps-tolerance", type=int, choices=(0, 1, 2), default=0,
                        help="Allowed shortfall in the playback mean (measurement only, default 0)")
    args = parser.parse_args()
    if args.fps_tolerance and not (args.transitions or args.check_private or args.check):
        parser.error("--fps-tolerance requires a playback check")
    if args.transitions and (args.check or args.check_private):
        parser.error("--transitions uses its own sampling schedule and private WS check")
    if args.wall and (args.transitions or args.check or args.check_private or args.layout != "2.2"):
        parser.error("--wall requires the current layout and has a separate memory profile")
    target = desktop()
    import measure as m
    import session as s

    s.STAGE = args.stage.resolve()
    assert len(list(s.LIB.glob("*.mp3"))) == 12
    for name in ("SideB.exe", "libEGL.dll", "libGLESv2.dll"):
        assert (s.STAGE / name).is_file()
    args.output.mkdir(parents=True, exist_ok=True)
    with (s.STAGE / "SideB.exe").open("rb") as exe:
        (args.output / "build.sha256").write_text(hashlib.file_digest(exe, "sha256").hexdigest() + "\n")
    with tempfile.TemporaryDirectory() as tmp, (args.output / "frames.txt").open("wb", buffering=0) as log:

        home = Path(tmp)
        if args.extras:
            provision_extras(home, args.extras)
        proc = launch_isolated(s, home, target, log)
        try:
            h = s.window(proc)
            time.sleep(1.5)
            w, v = s.g.GetClientRect(h)[2:]
            x, y, r, b = s.g.GetWindowRect(h)
            s.g.SetWindowPos(h, 0, 0, 0, WIDTH+r-x-w, HEIGHT+b-y-v, 20)
            time.sleep(0.7)
            assert s.g.GetClientRect(h)[2:] == (WIDTH, HEIGHT)
            assert any(Path(i.path).name.lower() == "libglesv2.dll" for i in proc.memory_maps())
            play, cover = control_centers(args.layout)
            s.click(h, *play)
            with (args.output / "samples.csv").open("w", newline="") as f:
                writer = csv.writer(f)
                writer.writerow(["phase", "seconds", "uss_MiB", "cpu_pct", "gpu_engine_pct",
                                 "dedicated_MiB", "shared_MiB", "rss_MiB", "commit_MiB", "processes", "private_ws_MiB", "interval_peak_MiB"])
                if args.wall:
                    cycles = [("wall", 12), ("return", 10)]
                elif args.transitions:
                    cycles = [("playing", 18), ("return", 7)] * 3
                else:
                    cycles = [("playing", 60), ("return", 10)]
                for phase, seconds in [("home", 8), *cycles]:
                    if phase == "playing":
                        s.click(h, *cover)
                    if phase == "wall":
                        s.click(h, WIDTH - 47, 48)
                    elif phase == "return" and args.wall:
                        s.click(h, WIDTH - 37, 36)
                    elif phase == "return":
                        s.g.PostMessage(h, 512, 0, 108+30*65536)
                        time.sleep(.32)
                        s.click(h, 108, 30)
                    log.write((phase+"\n").encode())
                    sample(m, proc, writer, phase, seconds)
                    f.flush()
                    if args.wall:
                        # The wall's title strip extends below the usual Home drag area.
                        x, y = s.g.ClientToScreen(h, (WIDTH // 2, 51))
                        point = (x & 0xffff) | ((y & 0xffff) << 16)
                        hit = s.g.SendMessage(h, win32con.WM_NCHITTEST, 0, point)
                        expected = win32con.HTCAPTION if phase == "wall" else win32con.HTCLIENT
                        assert hit == expected, (phase, hit)
                    if args.verify_audio:
                        if not m.active({proc.pid}):
                            raise RuntimeError(f"Windows audio session inactive after {phase}")
                        log.write(b"audio session active\n")
        finally:
            if proc.is_running():
                proc.terminate()
                proc.wait(8)

    trace = (args.output / "frames.txt").read_text(encoding="utf-8")
    if "audio stream error" in trace:
        raise SystemExit("Interrupted audio stream. Discard this run.")
    if args.transitions:
        check_transitions(args.output, tolerance=args.fps_tolerance)
    if args.check_private:
        check(args.output, windows=True, tolerance=args.fps_tolerance)
    if args.check:
        check(args.output, tolerance=args.fps_tolerance)


def check_transitions(output, *, tolerance=0):
    from itertools import groupby
    with (output / "samples.csv").open() as stream:
        groups = [(key, list(items)) for key, items in
                  groupby(csv.DictReader(stream), key=lambda r: r["phase"])]
    trace = (output / "frames.txt").read_text()
    blocks = trace.split("\nplaying\n")[1:]
    expected = [("home", 40)] + [("playing", 90), ("return", 35)] * 3
    if "skia backend opengl" not in trace.lower():
        raise SystemExit("Missing GPU playback trace")
    if [(key, len(rows)) for key, rows in groups] != expected or len(blocks) != 3:
        raise SystemExit("Incomplete transition trace")
    passed = True
    for number, block in enumerate(blocks, 1):
        rates = re.findall(r"second: (\d+)", block.partition("\nreturn\n")[0])
        if len(rates) < 16:
            raise SystemExit(f"Missing frames for cycle {number}")
        fps = statistics.mean(map(int, rates[-10:]))
        print(f"Cycle {number}: last 10 s mean {fps:.2f} FPS")
        passed &= fps >= 120 - tolerance
    for phase, rows in groups:
        if abs(float(rows[-1]["seconds"]) - len(rows)/5) > 1:
            raise SystemExit(f"Invalid sample duration for {phase}")
        values = [float(row["private_ws_MiB"]) for row in rows]
        peak = max(float(r["interval_peak_MiB"]) for r in rows)
        print(f"{phase}: peak {peak:.2f} MiB, last 10 s median {statistics.median(values[-50:]):.2f}")
        if phase == "return":
            passed &= peak < 80
        if phase == "playing":
            passed &= statistics.median(values[-50:]) < 60
        passed &= all(0 < value < 100 for value in values)
    if not passed:
        raise SystemExit("Transition target missed")


def check(output, windows=False, *, tolerance=0):
    with (output / "samples.csv").open() as stream:
        rows = list(csv.DictReader(stream))
    log = (output / "frames.txt").read_text()
    play = log.partition("\nplaying\n")[2].partition("\nreturn\n")[0]
    frames = [int(x) for x in re.findall(r"second: (\d+)", play)]
    if "skia backend opengl" not in log.lower() or len(frames) < 58:
        raise SystemExit("Missing GPU playback trace")
    passed = True
    for phase, samples in (("home", 40), ("playing", 300), ("return", 50)):
        group = [r for r in rows if r["phase"] == phase]
        if len(group) != samples or abs(float(group[-1]["seconds"]) - samples/5) > 1:
            raise SystemExit(f"Incomplete {phase} trace")
        metric = "private_ws_MiB" if windows else "uss_MiB"
        values = [float(r[metric]) for r in group]
        print(f"{phase}: median {statistics.median(values):.2f} MiB, peak {max(values):.2f} MiB")
        if windows and phase == "playing":
            steady = statistics.median(values[-150:])
            print(f"Steady: {steady:.2f} MiB")
            passed &= steady < 60
        if windows and phase == "return":
            peak = max(float(r["interval_peak_MiB"]) for r in group)
            print(f"Return including short peaks: {peak:.2f} MiB")
            passed &= peak < 80
        passed &= all(0 < value < (100 if windows else 80) for value in values)
    fps = statistics.mean(frames[-30:])
    print(f"Playing: last 30 s mean {fps:.2f} FPS, first intervals {frames[:3]}")
    if not passed or fps < 120 - tolerance:
        raise SystemExit("QHD target missed")


def sample(m, proc, writer, phase, seconds):
    q, ct = m.counters([proc.pid])
    try:
        assert ct["gpu"] and ct["vram"]
        prev = m.inspect_tree(proc)
        start = last = time.perf_counter()
        for i in range(1, seconds*5+1):
            deadline = start + i/5
            peak = 0
            # Reuse the last process list between full tree snapshots.
            while phase == "return" and time.perf_counter() < deadline:
                peak = max(peak, sum(private_working_set(pid) for pid in prev))
                time.sleep(min(.008, max(0, deadline-time.perf_counter())))
            time.sleep(max(0, deadline-time.perf_counter()))
            m.pd.CollectQueryData(q)
            rows = m.inspect_tree(proc)
            now = time.perf_counter()
            total = [sum(a) for a in zip(*rows.values())]
            cpu = sum(max(0, v[0]-prev[k][0]) for k, v in rows.items() if k in prev)
            gpu = max(m.value(j) for _, j in ct["gpu"])
            memory = [sum(m.value(j) for _, j in ct[k]) for k in ("vram", "shared")]
            current = sum(private_working_set(pid) for pid in rows)
            writer.writerow([phase, round(now-start, 4), round(total[3]/2**20, 3),
                             round(100*cpu/(now-last)/psutil.cpu_count(), 4), round(gpu, 4),
                             *[round(v/2**20, 3) for v in (*memory, total[4], total[5])], len(rows),
                             round(current/2**20, 3), round(max(peak, current)/2**20, 3)])
            prev, last = rows, now
    finally:
        m.pd.CloseQuery(q)


if __name__ == "__main__":
    run()
