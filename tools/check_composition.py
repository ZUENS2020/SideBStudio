"""Launch disposable, offline Side B profiles with trusted JS workers.

Session tests use the signed --stage when provided. Otherwise a development
worker from the matching official checkout is required. No installed files,
user grants or global shortcuts are touched.
"""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import wave
from zipfile import ZipFile

import psutil

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "out" / "composition"


def local_engine(home, official, enabled=False):
    path = home / "Plugins/javascript"
    path.mkdir(parents=True)
    worker = path / "worker.exe"
    shutil.copyfile(official / "target/release/sideb-javascript.exe", worker)
    manifest = json.loads((official / "native/javascript/plugin.json").read_bytes())
    manifest.update(platforms=["windows-x86_64"], files={"worker.exe": sha256(worker.read_bytes()).hexdigest()})
    raw = json.dumps(manifest, ensure_ascii=False, sort_keys=True).encode()
    (path / "plugin.json").write_bytes(raw)
    if not enabled:
        (path / "disabled").touch()
    (home / "test-catalog.json").write_text(json.dumps([sha256(raw).hexdigest()]))


def staged_engine(home, stage):
    from test_profile import provision

    catalog = provision(home, stage, ("javascript",))
    shutil.copyfile(catalog, home / "test-catalog.json")


def fixture(home, official, sdk, mode, extras=(), stage=None):
    from pack import package

    (home / "test-ui.flag").touch()
    if mode == "folders":
        with wave.open(str(home / "Test 夜行.wav"), "wb") as f:
            f.setparams((1, 2, 48000, 0, "NONE", "not compressed"))
            f.writeframes(bytes(48000 * 2 * 14))
        return
    if mode in ("hover", "material", "storefront", "visible", "large", "chrome"):
        return
    if mode == "settings":
        local_engine(home, official, enabled=True)
        return
    if mode == "mounted-directory":
        package(official / "sdk/folder-mount", home / "folder.sbp")
        tracks = home / "fixture" / "试听"
        tracks.mkdir(parents=True)
        for name in ("01 · 微光", "02 · 夜色"):
            with wave.open(str(tracks / f"{name}.wav"), "wb") as f:
                f.setparams((1, 2, 48000, 0, "NONE", "not compressed"))
                f.writeframes(bytes(48000 * 2 * 9))
        return

    if mode == "sessions":
        if stage:
            staged_engine(home, stage)
        else:
            local_engine(home, official, enabled=True)
        # Use the real packing directive and the same UTF-8 page helper as SDK authors.
        source = home / "paging"
        source.mkdir()
        shutil.copyfile(sdk / "remote-library/plugin.json", source / "plugin.json")
        (source / "main.js").write_text("""// @sideb/music-page
const rows = Array.from({length:64}, (_,i)=>({
    type:"track", key:String(i), title:"星の雨🎧".repeat(15), detail:"现场录音"
})).slice(input.offset);
return sideBPage(input, rows, {cursorAt:n=>String(input.offset+n)});
""", encoding="utf8")
        paths = [sdk / "native-panel", source]
    elif mode == "targets":
        paths = [sdk / "song-columns", official / "sdk/quick-controls"]
        (home / "Plugins").mkdir()
    elif mode in ("appearance", "resize"):
        paths = [official / "sdk" / name for name in extras]
        (home / "Plugins").mkdir()
    else:
        local_engine(home, official)
        paths = [sdk / "native-panel", *(official / "sdk" / key for key in (
            "quick-controls", "favorites-first", "folder-mount", "night-mode"
        ))]
    for path in paths:
        archive = package(path, home / (path.name + ".sbp"))
        with ZipFile(archive) as z:
            folder = home / "Plugins" / json.loads(z.read("plugin.json"))["id"]
            folder.mkdir()
            for name in z.namelist():
                assert name in ("plugin.json", "main.js")
                (folder / name).write_bytes(z.read(name))
    if mode in ("sessions","appearance","resize","targets"):
        return
    data = dict(api=2, id="dependent", kind="js-ui", name="歌曲信息", version="1.0.0",
                description="Integration test", declarative=True, depends={"quick-controls": "^1.0.0"},
                compatibility={"host": ">=2.1.0"}, files={},
                placements=[dict(target="page-home", id="more", title="音乐信息",
                                 layout=dict(order=["custom"], append=True, after="quick-controls", blocks=[
                                     dict(kind="text", col=0, row=0, span=12, bind="volume", label="输出音量")
                                 ]))])
    folder = home / "Plugins/dependent"
    folder.mkdir()
    (folder / "plugin.json").write_text(json.dumps(data), encoding="utf8")


def run(executable, home, mode, args):
    env = dict(os.environ, SIDEB_HOME=str(home), SIDEB_CATALOG=str(home / "test-catalog.json"),
               SIDEB_PROBE=mode, SIDEB_FIXTURES=str(home), SIDEB_W=str(args.width), SIDEB_H=str(args.height), SIDEB_REQUIRE_LENS="1")
    if mode in ("appearance","resize","targets"):
        assert args.library.is_dir()
        env["SIDEB_TEST_LIBRARY"] = str(args.library.resolve())
    phase = "startup"
    if args.stage and mode in ("appearance", "targets"):
        from test_profile import provision
        env["SIDEB_CATALOG"] = provision(home, args.stage, ("lyrics", "translation", "javascript"))
        # The real local lyrics parser may run on loading the demonstration
        # library. Check lazy UI workers independently in the composition test.
        phase = "demo-library"
    children = {}
    args = [executable, "--view-test"] + (["--demo"] if mode in ("composition", "visible") else [])
    start = time.monotonic()
    with subprocess.Popen(args, env=env) as app:
        proc = psutil.Process(app.pid)
        while app.poll() is None:
            if time.monotonic() - start > 55:
                app.kill()
                raise TimeoutError(mode)
            marker = home / "phase"
            if marker.exists():
                phase = marker.read_text() or phase
            try:
                workers = {p.pid for p in proc.children() if p.name().lower() == "worker.exe"}
            except psutil.NoSuchProcess:
                continue
            children.setdefault(phase, []).append(sorted(workers))
            time.sleep(.04)

    (home / "processes.json").write_text(json.dumps(children))
    if app.returncode or not (home / "success").exists():
        log = home / "view-error.txt"
        raise RuntimeError(log.read_text(encoding="utf8") if log.is_file() else f"{mode}: {app.returncode}")
    if "startup" in children:
        assert not any(children["startup"]), "worker started without an interaction"
    if mode == "composition":
        assert not any(children["mounted"])
        assert any(children["interaction"])
        assert not any(children["idle"][-4:]), "child did not expire"
        assert not any(children["retired"][-2:]), "child survived disable"
    print(mode, "passed", {k: max(map(len, v)) for k, v in children.items()}, flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("executable", type=Path)
    cli.add_argument("--official", type=Path, default=ROOT.parent / "SideB-Official-Plugins")
    cli.add_argument("--market", type=Path, default=ROOT.parent / "SideB-Plugins")
    cli.add_argument("--sdk", type=Path, default=ROOT.parent / "SideB-SDK/sdk")
    cli.add_argument("--only", choices=[
        "composition", "mounted-directory", "appearance", "sessions", "folders", "settings",
        "hover", "controls", "resize", "storefront", "visible", "targets", "material", "large", "chrome",
    ])
    cli.add_argument("--stage", type=Path, help="Use trusted defaults and the current signed JS engine")
    cli.add_argument("--previous-stage", type=Path, help="Also test paging with the 2.0 JS engine")
    cli.add_argument("--width", type=int, default=1180)
    cli.add_argument("--height", type=int, default=758)
    cli.add_argument("--library", type=Path, default=ROOT / "out/showcase/After Hours")
    cli.add_argument("--extras", nargs="*", default=[], choices=[
        "quick-controls", "night-mode", "favorites-first", "folder-mount"
    ])
    args = cli.parse_args()
    sys.path.insert(0, str(args.sdk))
    OUT.mkdir(exist_ok=True, parents=True)
    suite = Path(tempfile.mkdtemp(prefix="ui-", dir=OUT))
    print(suite, flush=True)
    modes = [args.only] if args.only else ["composition", "mounted-directory"]
    if args.only == "controls":
        modes = ["settings", "folders", "hover", "material", "chrome", "large"]
    for mode in modes:
        home = suite / mode
        home.mkdir()
        fixture(home, args.official, args.sdk, mode, args.extras, args.stage)
        if mode == "visible":
            from bench_composition import prepare
            assert args.stage, "--stage must contain signed defaults"
            prepare(home, args.stage / "Plugins", "visible")
        if mode == "storefront":
            assert args.stage, "--stage must contain signed defaults"
            staged_engine(home, args.stage)
            (home / "Plugins/javascript/disabled").touch()
            shutil.copyfile(args.market / "index.json", home / "example-index.json")
        if mode == "sessions":
            if args.previous_stage:
                staged_engine(home / "released", args.previous_stage)
            subprocess.run([args.executable.resolve(), home], timeout=40, check=True)
        else:
            run(args.executable.resolve(), home, mode, args)


if __name__ == "__main__":
    main()
