"""Refresh build inputs from reviewed GitHub commits. Never execute publisher code."""
import argparse
import json
from pathlib import Path
import re
import subprocess

from essentials import BASIC, HERE, LOCK, MANIFEST, sha


def get(repo, commit, path):
    if not re.fullmatch("[a-f0-9]{40}", commit):
        raise ValueError("Expected a full lowercase Git commit")
    return subprocess.check_output([
        "curl", "-qfsS", "--max-filesize", "2097152", "--retry", "2", "--max-time", "45",
        f"https://raw.githubusercontent.com/ZUENS2020/{repo}/{commit}/{path}",
    ])


def main():
    cli = argparse.ArgumentParser()
    cli.add_argument("official", help="Official binary release commit")
    cli.add_argument("source", help="Official source commit")
    cli.add_argument("essentials", help="Reviewed Essentials commit")
    args = cli.parse_args()
    if not re.fullmatch("[a-f0-9]{40}", args.source):
        raise ValueError("Expected source SHA")
    receipt = json.loads(get("SideB-Official-Plugins", args.official, f"releases/{args.source}/release.json"))
    data = get("SideB-Essentials", args.essentials, MANIFEST)
    basics = json.loads(data)
    target = "windows-x86_64"
    if (receipt["source"] != args.source or set(receipt["targets"]) != {target}
            or set(basics["targets"]) != {target} or set(basics["targets"][target]) != set(BASIC)):
        raise ValueError("Unexpected release or Essentials selection")
    receipt["commit"] = args.official
    for name, pin in receipt["targets"][target].items():
        if (not re.fullmatch("[a-z][a-z0-9-]*", name)
                or pin["path"] not in [f"{d}/{name}.sbp" for d in (target, "portable")]
                or not re.fullmatch("[a-f0-9]{64}", pin["sha256"])):
            raise ValueError(name)
    approved = {"ncm","converter","cloudmusic","effects"}
    receipt["targets"][target] = {k:v for k,v in receipt["targets"][target].items() if k in approved}
    if set(receipt["targets"][target]) != approved:
        raise ValueError("Unexpected optional plugin set")
    registry = json.loads(get("SideB-Plugins", basics["registry"], "index.json"))
    manifests = {}
    for key, pin in basics["targets"][target].items():
        item, = [row for row in registry["packages"] if row["id"] == key
                 and all(row[k] == v for k, v in pin.items())]
        manifest = json.loads(item["manifest"])
        if manifest["api"] != 2 or not manifest.get("signature") or manifest["kind"] != key:
            raise ValueError(f"Expected a signed API 2 package for {key}")
        if "worker.exe" in manifest["files"]:
            manifests[key] = sha(item["manifest"].encode())
    (HERE / "tools/essential-manifests.json").write_bytes(
        (json.dumps(manifests, indent=2, sort_keys=True) + "\n").encode()
    )
    script = HERE / "tools/essentials.py"
    contents = script.read_text(encoding="utf8")
    for key, value in [("COMMIT", args.essentials), ("LOCK_SHA", sha(data))]:
        contents, count = re.subn(f'(?m)^{key} = "[a-f0-9]+"$', f'{key} = "{value}"', contents)
        if count != 1:
            raise ValueError(key)
    script.write_bytes(contents.encode())
    LOCK.write_bytes(data)
    Path(__file__).with_name("official.lock.json").write_bytes(
        (json.dumps(receipt, indent=2, sort_keys=True) + "\n").encode()
    )


if __name__ == "__main__":
    main()
