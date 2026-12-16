"""Stage only ANGLE and notices from a SHA-256 pinned upstream Windows build."""
import hashlib
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

VERSION = "v43.9.2"
ARCHIVE = f"electron-{VERSION}-win32-x64.zip"
SHA256 = "fbb58f5b5d0d013079875225d875444ae0909d90218f7a394b3a4bb40e2ade2b"


def checked(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest() == SHA256


def runtime(cache: Path, dest: Path):
    archive = cache / ARCHIVE
    if not archive.exists():
        url = f"https://github.com/electron/electron/releases/download/{VERSION}/{ARCHIVE}"
        with tempfile.TemporaryDirectory(dir=cache) as tmp:
            path = Path(tmp) / ARCHIVE
            subprocess.run(["curl", "-fsSL", "--retry", "3", "--max-time", "600",
                            "--proto", "=https", "-o", path, url], check=True)
            if not checked(path):
                raise ValueError("Invalid upstream ANGLE archive digest")
            path.replace(archive)
    elif not checked(archive):
        raise ValueError(f"Bad checksum for {archive}")
    files = {}
    with zipfile.ZipFile(archive) as z:
        for name in ("libEGL.dll", "libGLESv2.dll", "LICENSES.chromium.html", "LICENSE"):
            target = "LICENSE.electron.txt" if name == "LICENSE" else name
            files[target] = dest / target
            with z.open(name) as src, files[target].open("wb") as dst:
                shutil.copyfileobj(src, dst)
    return files
