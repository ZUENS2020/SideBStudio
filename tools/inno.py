"""Build only with a pinned portable Inno Setup compiler, outside the app."""
import hashlib
from pathlib import Path
import subprocess
import tempfile

VERSION = "7.1.1"
SHA256 = "8a5a6711c3766a6e5fb74f280ba0e3551e719ce94538d901fdbd1f8f9920b3f0"
URL = ("https://github.com/jrsoftware/issrc/releases/download/is-7_1_1/"
       "innosetup-7.1.1-x64.exe")


def compiler():
    root = Path(__file__).resolve().parents[1] / "target" / ("inno-" + VERSION)
    iscc = root / "ISCC.exe"
    if not iscc.is_file():
        root.parent.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=root.parent) as temp:
            bootstrap = Path(temp) / "inno.exe"
            subprocess.run(["curl.exe", "-qfsSL", "--proto", "=https", "--retry", "2",
                            "--max-time", "120", "-o", bootstrap, URL], check=True)
            if hashlib.sha256(bootstrap.read_bytes()).hexdigest() != SHA256:
                raise ValueError("Inno Setup digest mismatch")
            subprocess.run([bootstrap, "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART",
                            "/SP-", "/CURRENTUSER", "/PORTABLE=1", "/NOICONS",
                            "/DIR=" + str(root)], check=True, timeout=120,
                           creationflags=subprocess.CREATE_NO_WINDOW)
    if not iscc.is_file():
        raise RuntimeError("Portable ISCC missing")
    return iscc


if __name__ == "__main__":
    print(compiler())
