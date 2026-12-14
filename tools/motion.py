"""Render the app at 100% Windows display scale, using an isolated profile."""
from pathlib import Path
from test_profile import provision
import tempfile, subprocess, os, shutil
root = Path.cwd()
with tempfile.TemporaryDirectory(dir=root/"out") as d:
    temp = Path(d)
    frames = temp/"out/motion"
    frames.mkdir(parents=True)
    shutil.copyfile(root/"out/profile/library.sqlite", temp/"library.sqlite")
    subprocess.run([root/"target/release/side-b-studio.exe", "--motion"], cwd=temp,
                   env=dict(os.environ, SIDEB_HOME=d,SIDEB_CATALOG=provision(d)), timeout=24, check=True)
    paths = sorted(frames.glob("*.rgba"))
    assert len(paths)==145 and all(p.stat().st_size==1180*758*4 for p in paths)
    with subprocess.Popen(["ffmpeg","-loglevel","error","-y","-f","rawvideo","-pix_fmt","rgba",
                           "-s","1180x758","-r","25","-i","-","-c:v","libx264","-crf","16",
                           "-pix_fmt","yuv420p","-movflags","+faststart",root/"out/SideB-motion.mp4"],
                          stdin=subprocess.PIPE) as encoder:
        for path in paths:
            encoder.stdin.write(path.read_bytes())
    assert encoder.returncode==0
    print("Validated", len(paths), "frames")

