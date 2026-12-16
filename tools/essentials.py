"""Materialize the three reviewed binary packages without executing upstream code."""

import argparse
import hashlib
import io
import json
import subprocess
import zipfile
from pathlib import Path

from bundles import HERE, host_target

COMMIT = "c25e9394febd8151bffdb55527b85850b2a17732"
LOCK_SHA = "5a743ef6a9ae0697fd6f69b9bc4e3f5376aea3df2e00b6bb634cbdf752409e22"
LOCK = HERE / "tools/essentials.lock.json"
BASIC = ("javascript", "lyrics", "translation")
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
        if (sorted(z.namelist()) != ["plugin.json", worker] or
                m["id"] != name or m["kind"] != name or m["api"] != 1 or
                m["version"] != pin["version"] or m["platforms"] != [target] or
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
