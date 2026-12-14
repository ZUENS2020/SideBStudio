"""Warm launch with cached real metadata, then a synthetic 100k-track set."""
from test_profile import provision
import os, pathlib, time, psutil, subprocess, tempfile, statistics
exe=pathlib.Path("target/release/side-b-studio.exe").absolute()
with tempfile.TemporaryDirectory() as home:
    catalog=provision(home)
    ready=pathlib.Path(home)/"ready"
    results=[]
    for i in range(8):
        ready.unlink(missing_ok=True)
        args=["--demo","--large"] if i==7 else []
        start=time.perf_counter()
        p=subprocess.Popen([exe,"--bench"]+args,env=dict(os.environ,SIDEB_HOME=home,SIDEB_CATALOG=catalog),creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            while not ready.exists() and time.perf_counter()-start<6 and p.poll() is None:time.sleep(.002)
            assert ready.exists()
            ms=round(1000*(time.perf_counter()-start),1)
            proc=psutil.Process(p.pid)
            time.sleep(1.6)
            uss=round(proc.memory_full_info().uss/1048576,2)
            assert p.wait(timeout=6)==0
            if 0<i<7:results.append((ms,uss))
            print(i,ms,uss,flush=True)
        finally:
            if p.poll() is None:p.terminate()
    print("warm medians",*[statistics.median(x) for x in zip(*results)],"p95",max(x[0] for x in results))
