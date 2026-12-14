import json
import os
import pathlib
import sqlite3
import subprocess
import tempfile
import time

import psutil
from test_profile import provision

exe = pathlib.Path("target/release/side-b.exe").absolute()
with tempfile.TemporaryDirectory() as d:
    catalog = provision(d)
    if not os.environ.get("SIDEB_TEST_LIBRARY"):
        raise SystemExit(
            "Provide SIDEB_TEST_LIBRARY with a small comparison library with NCM and multiple albums"
        )
    for trial in range(3):
        p = subprocess.Popen(
            [exe, "--selfcheck"],
            env=dict(os.environ, SIDEB_HOME=d, SIDEB_CATALOG=catalog),
            creationflags=subprocess.CREATE_NO_WINDOW,
        )
        try:
            proc = psutil.Process(p.pid)
            time.sleep(2)
            cpu = proc.cpu_percent(1) / psutil.cpu_count()
            info = proc.memory_full_info()
            assert p.wait(timeout=8) == 0
            db = sqlite3.connect(pathlib.Path(d) / "library.sqlite")
            session = json.loads(
                db.execute("select v from kv where k='session'").fetchone()[0]
            )
            db.close()
            assert session["pos"] > 1 and len(session["lists"]["Test list"]) == 1
            print(
                trial,
                round(info.uss / 1048576, 2),
                "MiB",
                round(cpu, 3),
                "CPU %",
                round(session["pos"], 2),
                "s persisted",
                flush=True,
            )
        finally:
            if p.poll() is None:
                p.terminate()
