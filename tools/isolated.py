"""Run a Side B Python probe and all its windows on a private Windows desktop."""
import argparse
import msvcrt
import os
from pathlib import Path
import subprocess
import sys

import win32event
import win32process

from showcase.qhd import desktop


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("script", type=Path)
    cli.add_argument("args", nargs=argparse.REMAINDER)
    args = cli.parse_args()
    out = Path(__file__).resolve().parents[1] / "out/composition"
    out.mkdir(parents=True, exist_ok=True)
    log = out / (args.script.stem + "-run.log")
    print(log, flush=True)
    startup = win32process.STARTUPINFO()
    startup.lpDesktop = desktop()
    startup.dwFlags = subprocess.STARTF_USESTDHANDLES
    cmd = subprocess.list2cmdline([sys.executable, "-X", "utf8", "-u", str(args.script), *args.args])
    with log.open("w+b") as stream, open(os.devnull, "rb") as null:
        startup.hStdOutput = startup.hStdError = msvcrt.get_osfhandle(stream.fileno())
        startup.hStdInput = msvcrt.get_osfhandle(null.fileno())
        for handle in (startup.hStdInput, startup.hStdOutput):
            os.set_handle_inheritable(handle, True)
        proc, thread, _, _ = win32process.CreateProcess(
            sys.executable, cmd, None, None, True, subprocess.CREATE_NO_WINDOW, None, os.getcwd(), startup
        )
        thread.Close()
        try:
            win32event.WaitForSingleObject(proc, win32event.INFINITE)
            code = win32process.GetExitCodeProcess(proc)
        finally:
            proc.Close()
        stream.seek(0)
        print(stream.read().decode("utf8", "replace").rstrip())
        return code


if __name__ == "__main__":
    sys.exit(main())
