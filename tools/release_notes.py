"""Validate release identity and create notes without requiring publication access."""

import hashlib
import json
import re
import sys
import tomllib
import zipfile
from pathlib import Path


def check(folder, tag, commit):
    version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf-8"))[
        "workspace"
    ]["package"]["version"]
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag) or tag != f"v{version}":
        raise ValueError(f"{tag} does not match v{version}")
    with zipfile.ZipFile(folder / f"SideB-{tag}-Source.zip") as source:
        if source.comment.decode() != commit:
            raise ValueError("Release source and checkout do not match")
    expected = {
        f"SideB-{tag}-SHA256SUMS.txt",
        f"SideB-{tag}-Setup-x64.exe",
        f"SideB-{tag}-Source.zip",
        f"SideB-{tag}-SDK.zip",
    }
    expected.update({f"SideB-{tag}-Windows-x86_64.zip", f"SideB-{tag}-Windows-x86_64-Plugins.zip"})
    if {p.name for p in folder.iterdir()} != expected:
        raise ValueError("Release assets do not match Windows x64")
    sections = re.split(
        r"(?m)^## ([^\n]+)\n", Path("CHANGELOG.md").read_text(encoding="utf-8")
    )
    if len(sections) < 3 or sections[1].strip() != version or not sections[2].strip():
        raise ValueError("Add this release at the top of CHANGELOG.md")
    return (
        sections[2].strip()
        + f"\n\n**Windows x64** · `SideB-{tag}-Setup-x64.exe` 包含运行库。首次启动自动从 GitHub 下载基础插件。升级前请从托盘退出。\n\n校验值见 `SideB-{tag}-SHA256SUMS.txt`。\n"
    )


def verify_remote(folder, remote):
    local = {}
    for p in folder.iterdir():
        with p.open("rb") as data:
            local[p.name] = "sha256:" + hashlib.file_digest(data, "sha256").hexdigest()
    if len(remote) != len(local) or {a["name"]: a["digest"] for a in remote} != local:
        raise ValueError("GitHub upload differs from local release files")


if __name__ == "__main__":
    root = Path(sys.argv[1])
    if sys.argv[2] == "--verify-upload":
        verify_remote(root, json.load(sys.stdin))
    else:
        print(check(root, sys.argv[2], sys.argv[3]))
