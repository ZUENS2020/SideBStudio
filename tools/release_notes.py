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
    with zipfile.ZipFile(folder / "SideB-Source.zip") as source:
        if source.comment.decode() != commit:
            raise ValueError("Release source and checkout do not match")
    expected = {
        "SHA256SUMS.txt",
        "SideB-Setup-x64.exe",
        "SideB-Source.zip",
        "SideB-SDK.zip",
    }
    for target in ("Windows-x86_64", "macOS-aarch64", "macOS-x86_64", "Linux-x86_64"):
        prefix = "SideB-" + target
        expected.add(prefix + (".tar.gz" if target.startswith("Linux") else ".zip"))
        expected.add(prefix + "-Plugins.zip")
    if {p.name for p in folder.iterdir()} != expected:
        raise ValueError("Release assets do not match the four supported platforms")
    sections = re.split(
        r"(?m)^## ([^\n]+)\n", Path("CHANGELOG.md").read_text(encoding="utf-8")
    )
    if len(sections) < 3 or sections[1].strip() != version or not sections[2].strip():
        raise ValueError("Add this release at the top of CHANGELOG.md")
    return (
        sections[2].strip()
        + "\n\n**Windows x64** · `SideB-Setup-x64.exe` 包含运行库和基础插件。升级前请从托盘退出。\n\n**macOS / Linux** · 选择对应架构的主程序和可选插件包。校验值见 `SHA256SUMS.txt`。\n"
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
