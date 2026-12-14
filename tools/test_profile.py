"""Trusted QA packages only. Production installs always go through Store."""

import hashlib
import json
import os
import zipfile
from pathlib import Path


def provision(home, stage=None, ids=("studio", "lyrics", "translation", "ncm")):
    stage = Path(stage or os.environ.get("SIDEB_STAGE", "out/dev")).resolve()
    catalog = stage / "sideb.catalog.json"
    pins = set(json.loads(catalog.read_bytes()))
    for name in ids:
        with zipfile.ZipFile(stage / "Plugins" / f"{name}.sbp") as z:
            raw = z.read("plugin.json")
            assert hashlib.sha256(raw).hexdigest() in pins
            meta = json.loads(raw)
            assert meta["id"] == name and meta["api"] == 1
            folder = Path(home) / "Plugins" / name
            folder.mkdir(parents=True, exist_ok=True)
            (folder / "plugin.json").write_bytes(raw)
            for rel, digest in meta["files"].items():
                assert rel in ("worker", "worker.exe")
                data = z.read(rel)
                assert hashlib.sha256(data).hexdigest() == digest
                output = folder / rel
                output.write_bytes(data)
                output.chmod(0o755)
    return str(catalog)
