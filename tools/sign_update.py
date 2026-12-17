"""Only the tag publisher receives the private signing key."""
import base64
import hashlib
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile


def sign(folder, tag):
    if not re.fullmatch(r"v[0-9]+[.][0-9]+[.][0-9]+", tag):
        raise ValueError("invalid tag")
    installer = folder / f"SideB-{tag}-Setup-x64.exe"
    digest = hashlib.sha256(installer.read_bytes()).hexdigest()
    message = f"SideB/stable/windows-x64/{tag}/{installer.stat().st_size}/{digest}"
    key = base64.b64decode(os.environ.pop("SIDEB_RELEASE_ED25519"), validate=True)
    with tempfile.TemporaryDirectory() as temp:
        root = Path(temp)
        private = root / "key.der"
        private.write_bytes(key)
        public = subprocess.check_output(["openssl", "pkey", "-inform", "DER",
            "-in", private, "-pubout", "-outform", "DER"])
        if public != bytes.fromhex("302a300506032b6570032100") + Path("src/update-key.pub").read_bytes():
            raise ValueError("signing key does not match the player")
        payload = root / "payload"
        payload.write_bytes(message.encode("ascii"))
        signature = subprocess.check_output(["openssl", "pkeyutl", "-sign", "-rawin",
            "-inkey", private, "-keyform", "DER", "-in", payload])
        if len(signature) != 64:
            raise ValueError("invalid Ed25519 signature")
        installer.with_suffix(".sig").write_bytes(signature)


if __name__ == "__main__":
    sign(Path(sys.argv[1]), sys.argv[2])
