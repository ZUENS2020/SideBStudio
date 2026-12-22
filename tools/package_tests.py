"""Isolated integration checks for the staged host and its actual .sbp files."""

import argparse
import csv
import hashlib
import json
import math
import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import wave
from pathlib import Path

from bundles import HERE, host_target, stage, sdk_root


def fixtures(folder):
    folder.mkdir(parents=True)
    song = folder / "Test 夜行.wav"
    with wave.open(str(song), "wb") as f:
        f.setparams((1, 2, 44100, 0, "NONE", "not compressed"))
        block = b"".join(
            struct.pack("<h", round(math.sin(2 * math.pi * 330 * i / 44100) * 400))
            for i in range(44100)
        )
        f.writeframes(block * 15)
    for stem in [
        "Cloud",
        "Script",
        "Pattern",
        "星の旅",
        "非常に長い曲名 " * 6 + "夜の電車",
    ]:
        shutil.copy2(song, folder / f"{stem}.wav")
    (folder / "Test 夜行.LRC").write_text(
        "[00:00.05]夜行\n[00:02]曙光", encoding="utf-8"
    )
    (folder / "Test 夜行.t.lrc").write_text("[00:00.08]Night", encoding="utf-8")
    (folder / "Cloud.netease.json").write_text(
        json.dumps(
            {
                "yrc": {"lyric": "[0,1000](0,500,0)早(500,500,0)安"},
                "tlyric": {"lyric": "[00:00.00]Morning"},
            }
        ),
        encoding="utf-8",
    )
    (folder / "Script.lines.lyrics.json").write_text(
        json.dumps([{"ms": 0, "text": "散步", "translation": "Walk"}]), encoding="utf-8"
    )
    (folder / "Pattern.karaoke.lrc").write_text("[00:00.08]自由", encoding="utf-8")
    if shutil.which("ffmpeg") and shutil.which("ffprobe"):
        nested = folder / "第二张专辑"
        nested.mkdir()
        for ext, encoder in [
            ("mp3", "libmp3lame"),
            ("flac", "flac"),
            ("m4a", "aac"),
            ("ogg", "libvorbis"),
            ("opus", "libopus"),
            ("aiff", "pcm_s16be"),
            ("wma", "wmav2"),
        ]:
            subprocess.run(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-nostdin",
                    "-i",
                    song,
                    "-c:a",
                    encoder,
                    "-metadata",
                    "artist=テスト",
                    "-metadata",
                    "title=夜色",
                    nested / ("有标签." + ext),
                ],
                check=True,
            )
    return song


def snapshot(folder):
    return {
        path: hashlib.sha256(path.read_bytes()).hexdigest()
        for path in folder.rglob("*")
        if path.is_file()
    }


def run(args, data):
    data.mkdir(parents=True, exist_ok=True)
    stage_dir = data / "stage"
    app, _ = stage(args.bin, stage_dir, host_target(), not args.without_sandbox)
    sdk = sdk_root() / "sdk"
    sys.path.insert(0, str(sdk))
    from pack import package

    # Examples live only in the disposable integration-test profile.
    for folder in ("domain-example","track-inspector","lined","artist","sidecar"):
        fixture = sdk / folder
        name = json.loads((fixture / "plugin.json").read_bytes())["id"]
        package(fixture, stage_dir / "Plugins" / (name + ".sbp"))
    fixture_provider = data / "synthetic-provider"
    fixture_provider.mkdir()
    # Verify grants and caching end-to-end without an HTTP request.
    (fixture_provider / "plugin.json").write_text(
        json.dumps(
            {
                "api": 2,
                "id": "qa-timed",
                "name": "QA timed",
                "description": "Fixture",
                "version": "2.0.0",
                "kind": "js-provider",
                "requires": ["javascript"],
                "domains": ["example.org", "other.example.org", "translation.example.org"],
                "sources": [
                    {"id": key, "name": title, "domains": [domain], "capabilities": ["lyrics.fetch", "lyrics.refresh"], "outputs": ["line"]}
                    for key, title, domain in [("first","QA timed","example.org"),("second","Alternative","other.example.org")]
                ] + [{
                    "id": "bilingual", "name": "QA translations", "domains": ["translation.example.org"],
                    "capabilities": ["lyrics.fetch", "lyrics.supplement"], "outputs": ["line", "translation"],
                }],
            }
        ),
        encoding="utf-8",
    )
    (fixture_provider / "main.js").write_text(
        'if (input.protocol!==2 || input.grants.length!==1) return {};'
        'if (input.sourceId==="bilingual") {'
        ' if(input.purpose!=="translation" || input.operation!=="lyrics.fetch" || input.grants[0]!=="translation.example.org") return {};'
        ' if(Object.keys(input.track).sort().join()!=="album,artist,seconds,title" || "sheet" in input || "path" in input) return {};'
        ' return {lyric:"[00:00.50]Daybreak\\n[00:02.40]Sunrise",translation:"[00:00.50]黎明\\n[00:02.40]日出"};'
        '}'
        'if (input.purpose) throw new Error("invalid route");'
        'if (input.sourceId==="second") return {lyric:"[00:00.10]Alternate"};'
        'if (Object.keys(input.track).length!==4 || input.track.title!=="Morning") return {};\n'
        'return {lyric:"[00:00.10]Daybreak\\n[00:02]Sunrise"};',
        encoding="utf-8",
    )
    package(fixture_provider, stage_dir / "Plugins/qa-timed.sbp")
    lib = data / "fixtures"
    song = fixtures(lib)
    before = snapshot(lib)
    home = data / "integration"
    home.mkdir()
    (home / "test-only").touch()
    env = dict(
        os.environ,
        SIDEB_HOME=str(home),
        SIDEB_CATALOG=str(stage_dir / "sideb.catalog.json"),
        SIDEB_FIXTURES=str(lib),
    )
    if args.real:
        env["SIDEB_REAL_LIBRARY"] = str(args.real.resolve())
    subprocess.run(
        [
            "cargo",
            "test",
            "--release",
            "--locked",
            "-p",
            "side-b",
            "--test",
            "packages",
            "--",
            "--ignored",
            "--nocapture",
        ],
        check=True,
        env=env,
        cwd=HERE,
    )
    assert snapshot(lib) == before, "Input files changed"
    if not args.ui:
        return

    def invoke(mode, profile, folder=None, size=(1180, 758), ncm=0):
        out = data / profile
        out.mkdir(exist_ok=True)
        ctx = dict(
            env,
            SIDEB_HOME=str(out),
            SIDEB_PROBE=mode,
            SIDEB_W=str(size[0]),
            SIDEB_H=str(size[1]),
            SIDEB_NCM_COUNT=str(ncm),
        )
        if mode == "material" and sys.platform == "win32":
            ctx["SIDEB_REQUIRE_LENS"] = "1"
        if folder:
            ctx["SIDEB_TEST_LIBRARY"] = str(folder)
        else:
            ctx.pop("SIDEB_TEST_LIBRARY", None)
        marker = out / "success"
        marker.unlink(missing_ok=True)
        start = time.monotonic()
        with subprocess.Popen([app, "--view-test"], env=ctx) as proc:
            try:
                if mode == "watch":
                    for _ in range(100):
                        if (out / "ready").exists():
                            break
                        time.sleep(0.1)
                    copy = folder / "自动刷新.wav"
                    shutil.copy2(song, copy)
                    for _ in range(75):
                        if (out / "added").exists():
                            break
                        time.sleep(0.1)
                    copy.unlink()
                rc = proc.wait(timeout=65)
            except BaseException:
                proc.kill()
                raise
        err = out / "view-error.txt"
        if rc != 0 or not marker.is_file():
            raise RuntimeError(
                f"{mode} exited {rc}: "
                + (err.read_text(encoding="utf-8") if err.exists() else "no report")
            )
        print(
            f"Native window {mode} passed, {time.monotonic() - start:.2f}s", flush=True
        )

    if sys.platform != "darwin":
        invoke("chrome", "chrome")
    invoke("folders", "folders")
    # Detach was completed through the real confirmation button. The two
    # original directories and all five imported tracks must still be intact.
    copy_home = data / "folders"
    original = song.read_bytes()
    for name, count in [("日常", 4), ("待选", 2), ("收藏", 5)]:
        tracks = list((copy_home / name).glob("*.wav"))
        assert len(tracks) == count, (name, tracks)
        assert all(p.read_bytes() == original for p in tracks)
    assert (copy_home / "日常/晨光.lrc").read_bytes() == b"[00:03]morning"
    assert (copy_home / "日常/cover.jpg").read_bytes() == b"cover"
    invoke("settings", "settings")
    if "software" not in env.get("SLINT_BACKEND", "").lower():
        invoke("material", "material")
        if (data / "material/pill.txt").exists():
            invoke("hover", "hover")
            with (data / "hover/hover.csv").open(encoding="utf-8") as samples:
                rows = list(csv.DictReader(samples))
            assert len(rows) == 71
            for axis in ("x", "y"):
                centers = [float(row[axis]) for row in rows]
                assert max(centers) - min(centers) < 0.65, (axis, centers)
                assert abs(centers[-1] - centers[0]) < 0.06, (axis, centers)
                hold = centers[47:50]
                assert max(hold) - min(hold) < 0.04, (axis, hold)
            weights = [float(row["weight"]) for row in rows]
            assert min(weights[47:50]) > 1.05 * weights[0], weights
            print((data / "material/pill.txt").read_text(encoding="utf-8"))
    invoke("empty", "empty")
    invoke("large", "large", size=(960, 635))
    invoke("watch", "watch", lib)
    invoke("install", "install", lib)
    if args.real:
        invoke("install", "actual", args.real.resolve(), ncm=args.ncm)
    assert before == snapshot(lib)


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("--bin", type=Path, default=HERE / "target/release")
    cli.add_argument("--out", type=Path)
    cli.add_argument("--real", type=Path)
    cli.add_argument("--ncm", type=int, default=33)
    cli.add_argument(
        "--ui",
        "--windows",
        action="store_true",
        help="Run native UI probes. Build with view-tests first.",
    )
    cli.add_argument("--without-sandbox", action="store_true")
    args = cli.parse_args()
    if args.out:
        run(args, args.out.resolve())
    else:
        with tempfile.TemporaryDirectory(prefix="sideb-test-") as tmp:
            run(args, Path(tmp))
