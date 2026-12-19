"""Run the SDK packer, registry and host on the same offline fixture corpus."""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from bench_composition import prepare

ROOT = Path(__file__).resolve().parents[1]


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("probe", type=Path, help="cargo build -p sideb-engine --example check_catalog")
    cli.add_argument("--sdk", type=Path, default=ROOT.parent / "SideB-SDK")
    cli.add_argument("--market", type=Path, default=ROOT.parent / "SideB-Plugins")
    cli.add_argument("--official", type=Path, default=ROOT.parent / "SideB-Official-Plugins")
    cli.add_argument("--essentials", type=Path, default=ROOT.parent / "SideB-Essentials/Plugins")
    args = cli.parse_args()
    sdk = args.sdk / "sdk"
    sys.path[:0] = [str(sdk), str(args.market)]
    import catalog
    import pack
    import protocol_v2
    from jsonschema import Draft202012Validator
    from package import archive_sdk

    schema = Draft202012Validator(json.loads((sdk / "manifest-v2.schema.json").read_bytes()))
    with TemporaryDirectory(prefix="sideb-catalog-") as tmp:
        root = Path(tmp)
        (root / "test-ui.flag").touch()
        for folder in ("manifests", "examples", "invalid"):
            (root / folder).mkdir()
        archive_sdk(root / "sdk.zip", args.sdk)
        with ZipFile(root / "sdk.zip") as files:
            for path in ("sdk/composition.md", "sdk/music-page.js", "sdk/quick-controls/plugin.json",
                         "sdk/song-columns/plugin.json","sdk/song-columns/main.js",
                         "sdk/manifest-v2.schema.json", "sdk/ui.d.ts"):
                assert files.read(path) == (args.sdk / path).read_bytes()
        items = json.loads((args.market / "index.json").read_bytes())["packages"]
        catalog.check(items)
        catalog.check_dependencies([json.loads(i["manifest"]) for i in items])
        for i, item in enumerate(items):
            manifest = json.loads(item["manifest"])
            protocol_v2.validate(manifest)
            schema.validate(manifest)
            (root / "manifests" / f"{i}.json").write_text(item["manifest"], encoding="utf8")
        examples = []
        for source in (sdk, args.official / "sdk"):
            projects = sorted(source.glob("*/plugin.json"))
            assert projects, f"no example packages under {source}"
            for file in projects:
                target = root / "examples" / f"{len(examples)}.sbp"
                pack.package(file.parent, target)
                m, _ = catalog.inspect(target.read_bytes())
                schema.validate(m)
                examples.append(m["id"])
        tutorial = root / "tutorial"
        tutorial.mkdir()
        sample = (sdk / "composition.md").read_text(encoding="utf8").split("```json", 1)[1].split("```", 1)[0]
        (tutorial / "plugin.json").write_text(sample, encoding="utf8")
        archive = pack.package(tutorial, root / "examples/tutorial.sbp")
        info, _ = catalog.inspect(archive.read_bytes())
        schema.validate(info)
        examples.append(info["id"])
        template = json.loads((sdk / "quick-controls/plugin.json").read_bytes())
        # No command or shortcut collisions to mask the graph assertions.
        del template["commands"], template["placements"]
        template["appearance"] = dict(canvas=0x16161a)
        fixtures = dict(
            child=dict(depends={"base": "^1.0.0"}, conflicts={"other": "<2.0.0"}),
            base={}, upgrade=dict(id="base", version="2.0.0"), other={},
            left=dict(depends={"right": ">=1.0.0"}), right=dict(depends={"left": ">=1.0.0"}),
        )
        for name, patch in fixtures.items():
            m = dict(template, id=name, name=name, version="1.0.0")
            m.update(patch)
            (root / "plugin.json").write_text(json.dumps(m), encoding="utf8")
            pack.package(root, root / (name + ".sbp"))
            catalog.inspect((root / (name + ".sbp")).read_bytes())
        for i, patch in enumerate([
            dict(hooks=["app.ready"]), dict(depends={template["id"]: "^1.0.0"}),
            dict(depends={"peer": "*"}), dict(conflicts={"peer": "<2.0.0"}, depends={"peer": "^1.0.0"}),
            dict(commands=[dict(id="run", action="shell", title="Run")]), dict(session_protocol=1),
            dict(columns=[dict(field="path", title="路径")]),
            dict(columns=[dict(field="plays", title="播放", after="plays")]),
            dict(columns=[dict(field="plays", title="播放")] * 2),
        ]):
            m = dict(template, files={}, **patch)
            for validator in (protocol_v2.validate, catalog.validate):
                try:
                    validator(m)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f"{validator} accepted {patch}")
            with ZipFile(root / "invalid" / f"{i}.sbp", "w") as z:
                z.writestr("plugin.json", json.dumps(m))
        for group in ("empty", "essential", "many", "declarative", "visible"):
            prepare(root / group, args.essentials, group)
        subprocess.run([args.probe.resolve(), root], check=True)
        print(f"{len(items)} published manifests, {len(examples)} portable packages, invalid cases, "
              "dependency lifecycle and five startup profiles passed")


if __name__ == "__main__":
    main()
