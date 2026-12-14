"""Run from repo root after both release builds. Synthetic data, no user state."""
import os, subprocess, time, psutil, csv, pathlib, statistics, math
out=pathlib.Path("out/bench")
out.mkdir(parents=True,exist_ok=True)
ready=out/"ready"
rows=[]
with open(out/"bench.csv","w",newline="") as f:
    w=csv.writer(f)
    w.writerow(["exe","run","event_loop_ms","private_ws_MiB","private_commit_MiB","cpu_pct"])
    for run in range(7):
        for name in (["gpui-player","side-b-studio"] if run%2 else ["side-b-studio","gpui-player"]):
            ready.unlink(missing_ok=True)
            start=time.perf_counter()
            p=subprocess.Popen([f"target/release/{name}.exe","--bench","--demo"],env=dict(os.environ,SIDEB_HOME=str(out.absolute())),creationflags=subprocess.CREATE_NO_WINDOW)
            try:
                while not ready.exists() and time.perf_counter()-start<10 and p.poll() is None:time.sleep(.002)
                assert ready.exists(),(name,p.poll())
                ms=round(1000*(time.perf_counter()-start),1)
                proc=psutil.Process(p.pid)
                time.sleep(.50)
                info=proc.memory_full_info()
                cpu=proc.cpu_percent(1.25)/psutil.cpu_count()
                row=[name,run,ms,round(info.uss/1048576,2),round(info.private/1048576,2),round(cpu,3)]
                assert p.wait(timeout=5)==0
                print(row,flush=True)
                w.writerow(row);f.flush();rows.append(row)
            finally:
                if p.poll() is None:p.terminate()
for name in ["gpui-player","side-b-studio"]:
    a=[r for r in rows if r[0]==name and r[1]]
    print(name,"median",*[statistics.median(x) for x in list(zip(*a))[2:]],"P95",sorted(x[2] for x in a)[math.ceil(len(a)*.95)-1])
