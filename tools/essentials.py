"""Materialize the four reviewed packages without executing upstream code."""

import argparse
import hashlib
import io
import json
import subprocess
import zipfile
from pathlib import Path

from bundles import HERE, host_target

COMMIT = "e08a2bb9873bc5d42eabf1cbd4235b348e0959ad"
LOCK_SHA = "c9628369fe062e245c015414c037fd1b30a19d61d3f3cd7380f71df7e9c1b302"
LOCK = HERE / "tools/essentials.lock.json"
BASIC = ("javascript", "lrclib", "lyrics", "translation")
CACHE = HERE / "target/sideb-essentials"


def sha(data):
    return hashlib.sha256(data).hexdigest()


def fetch(suffix, digest):
    data = subprocess.check_output([
        "curl", "-qfsS", "--max-time", "60", "--retry", "2", "--max-filesize",
        "33554432", "https://raw.githubusercontent.com/ZUENS2020/" + suffix,
    ])
    if sha(data) != digest:
        raise ValueError("Pinned digest mismatch for " + suffix)
    return data


def pins(target):
    data = LOCK.read_bytes()
    if sha(data) != LOCK_SHA:
        raise ValueError("Essentials lock differs from the reviewed commit")
    lock = json.loads(data)
    result = lock["targets"][target]
    if lock["schema"] != 1 or sorted(result) != list(BASIC):
        raise ValueError("Unexpected Essentials set")
    return result


def validate(data, target, name, pin):
    if sha(data) != pin["sha256"]:
        raise ValueError("Wrong Essentials package: " + name)
    with zipfile.ZipFile(io.BytesIO(data)) as z:
        raw = z.read("plugin.json")
        m = json.loads(raw)
        worker = "worker.exe" if target.startswith("windows-") else "worker"
        if name == "lrclib":
            worker = "main.js"
            if m.get("kind") != "js-provider" or m.get("domains") != ["lrclib.net"] or m.get("requires") != ["javascript"]:
                raise ValueError("Unexpected provider")
        elif m["kind"] != name or m["platforms"] != [target] or not m.get("signature"):
            raise ValueError("Unexpected native plugin")
        if (sorted(z.namelist()) != sorted(["plugin.json", worker]) or
                m["id"] != name or m["api"] != 1 or m["version"] != pin["version"] or
                m["files"] != {worker: sha(z.read(worker))}):
            raise ValueError("Invalid Essentials metadata: " + name)
        return sha(raw)


def materialize(target, stage=None, optional=()):
    CACHE.mkdir(exist_ok=True, parents=True)
    for name, pin in pins(target).items():
        if pin["repository"] != "ZUENS2020/SideB-Official-Plugins":
            raise ValueError("Unknown Essentials publisher")
        digest = pin["sha256"]
        cached = CACHE / (digest + ".sbp")
        if cached.is_file():
            data = cached.read_bytes()
        else:
            data = fetch(f"SideB-Official-Plugins/{pin['commit']}/{pin['path']}", digest)
        validate(data, target, name, pin)
        if not cached.exists():
            cached.write_bytes(data)
        if stage:
            (stage / "Plugins" / (name + ".sbp")).write_bytes(data)
        print(target, name, pin["version"], pin["commit"])
    if stage:
        catalog = []
        for path in [*optional, *(stage / "Plugins" / (n + ".sbp") for n in BASIC)]:
            with zipfile.ZipFile(path) as z:
                raw = z.read("plugin.json")
                if {"worker", "worker.exe"}.intersection(json.loads(raw).get("files", {})):
                    catalog.append(sha(raw))
        (stage / "sideb.catalog.json").write_text(json.dumps(sorted(catalog)) + "\n", encoding="utf8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--all", action="store_true")
    args = parser.parse_args()
    remote = fetch(f"SideB-Essentials/{COMMIT}/essentials.json", LOCK_SHA)
    for target in json.loads(remote)["targets"] if args.all else [host_target()]:
        materialize(target)
