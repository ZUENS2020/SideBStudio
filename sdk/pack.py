"""Build a data-only association or script package, without Rust or a signing key."""

import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile


def package(project, destination):
    meta = json.loads((project / "plugin.json").read_text(encoding="utf-8"))
    kind = meta["kind"]
    if kind not in ("sidecar", "js-command", "js-lyrics", "js-ui", "js-provider"):
        raise ValueError("Only portable packages are supported here")
    files = {}
    if kind != "sidecar":
        source = (project / "main.js").read_bytes()
        source.decode("utf-8")
        if len(source) > 131072:
            raise ValueError("main.js exceeds 128 KiB")
        files["main.js"] = source
    meta["files"] = {p: hashlib.sha256(data).hexdigest() for p, data in files.items()}
    with ZipFile(destination, "w", compression=ZIP_DEFLATED) as output:

        def put(name, data):
            from zipfile import ZipInfo

            info = ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            info.external_attr = 0o100644 << 16
            output.writestr(info, data, compress_type=ZIP_DEFLATED)

        put(
            "plugin.json", json.dumps(meta, sort_keys=True, ensure_ascii=False).encode()
        )
        for key, value in files.items():
            put(key, value)
    return destination


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("directory", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    print(package(args.directory, args.output))
