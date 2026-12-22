"""Offline API 2 contract checks. This file is never loaded by Side B."""
from copy import deepcopy
import json
from pathlib import Path

from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parent


def read(name):
    return json.loads((ROOT / name).read_text(encoding="utf-8"))


schema = read("manifest.schema.json")
Draft202012Validator.check_schema(schema)
validator = Draft202012Validator(schema)


def accepts(doc, packed=False):
    if not validator.is_valid(doc) or packed != ("files" in doc):
        return False
    if doc["kind"] != "js-provider":
        return True
    sources = doc["sources"]
    ids = {source["id"] for source in sources}
    domains = {host for source in sources for host in source["domains"]}
    return len(ids) == len(sources) and domains == set(doc["domains"])


if __name__ == "__main__":
    example = read("netease-lyrics.json")
    assert accepts(example)
    assert accepts(read("lrclib.json"))
    duplicate = deepcopy(example)
    duplicate["sources"].append(dict(example["sources"][0], name="Duplicate"))
    assert not accepts(duplicate)
    assert not accepts(example, packed=True)
    fixture = dict(example, files={"main.js": "a" * 64})
    assert accepts(fixture, packed=True)
    assert not accepts(dict(fixture, files={"worker.exe": "a" * 64}), packed=True)
    assert not accepts(dict(example, api=1))
    assert not accepts(dict(example, priority=999))
    assert not accepts(dict(example, kind="python"))
    for changes in (
        {"id": "invalid id"},
        {"outputs": ["line"]},
        {"domains": ["other.example.org"]},
        {"domains": ["*.163.com"]},
        {"capabilities": ["lyrics.refresh"]},
        {"capabilities": ["lyrics.fetch", "lyrics.translate"]},
        {"outputs": ["translation"]},
    ):
        bad = deepcopy(example)
        bad["sources"][0].update(changes)
        assert not accepts(bad), changes
    common = {k: example[k] for k in ("api", "id", "version", "name", "description")}
    script = {"requires": ["javascript"]}
    samples = {
        "decoder": {"extensions": ["demo"]},
        "effects": {},
        "javascript": {},
        "lyrics": {"suffixes": ["lrc"]},
        "translation": {"requires": ["lyrics"], "suffixes": ["translated.lrc"]},
        "sidecar": {"suffixes": ["demo.lrc"]},
        "js-lyrics": dict(script, suffixes=["demo.lyrics.txt"]),
        "js-command": script,
        "js-ui": dict(script, placements=[{"target": "cache", "id": "info", "title": "Info"}]),
    }
    assert set(samples) | {"js-provider"} == set(schema["properties"]["kind"]["enum"])
    for kind, fields in samples.items():
        doc = dict(common, kind=kind, **fields)
        assert accepts(doc), kind
        assert not accepts(dict(doc, sources=example["sources"])), kind
        assert not accepts(dict(doc, requires=["unknown"])), kind
        if kind.startswith("js-"):
            assert not accepts(dict(doc, requires=["effects"])), kind
    print("API 2 checks passed")
