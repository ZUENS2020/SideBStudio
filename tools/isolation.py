from pathlib import Path
import socket, subprocess, shutil
base=Path("target/release").absolute()
def run(t,script):
    cmd=[base/"side-b-worker.exe",t,"offline-check",base/"python/python.exe" if t=="python" else shutil.which("node")]
    return subprocess.run(cmd,input=script,text=True,capture_output=True,timeout=10)
p=run("python","import json;print(json.dumps({'check':True}))")
assert p.returncode==0 and 'true' in p.stdout,p
p=run("js","console.log(42)")
assert p.returncode==0 and '42' in p.stdout,p
with socket.socket() as server:
    server.bind(("127.0.0.1",0))
    server.listen()
    port=server.getsockname()[1]
    with socket.create_connection(("127.0.0.1",port),timeout=1):server.accept()[0].close()
    p=run("js",f"require('net').connect({port},'127.0.0.1').on('connect',()=>process.exit(5)).on('error', e=>console.log(e.code))")
    print("loopback",p)
    assert p.returncode==0 and p.stdout.strip() in ('EACCES','ETIMEDOUT'),p
    server.settimeout(.3)
    try:
        server.accept()
        raise AssertionError("Unexpected connection")
    except TimeoutError:pass
p=run("js","while(true) {}")
assert p.returncode==124,p
print("PASS: JS, Python, blocked local connection, timeout")
