"""Export the public stills, header and looping previews from reviewed client captures."""

import argparse
import shutil
import subprocess
from pathlib import Path

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
MEDIA = HERE.parents[1] / "docs/media"


def banner():
    with sync_playwright() as tools:
        browser = tools.chromium.launch(channel="chrome", headless=True)
        try:
            page = browser.new_page(viewport={"width": 960, "height": 430}, device_scale_factor=2)
            page.goto((HERE / "banner.html").as_uri())
            page.evaluate("document.fonts.ready")
            assert page.evaluate("Array.from(document.images).every(img => img.naturalWidth > 0)")
            page.screenshot(path=MEDIA / "side-b.png")
        finally:
            browser.close()


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source", type=Path, help="Only the isolated demo captures from record.py")
    args = cli.parse_args()
    for name in ("home", "lyrics", "mini", "up-next", "plugin", "extensions"):
        shutil.copyfile(args.source / f"{name}.png", MEDIA / f"{name}.png")
    # Use the last track in the recording as a static reduced-motion preview.
    subprocess.run(
        [
            "ffmpeg",
            "-nostdin",
            "-v",
            "error",
            "-y",
            "-sseof",
            "-0.15",
            "-i",
            args.source / "switch.mkv",
            "-frames:v",
            "1",
            MEDIA / "slow-orbit.png",
        ],
        check=True,
    )
    banner()
    for name in ("playback", "switch", "theme"):
        path = MEDIA / f"{name}.webp"
        subprocess.run(
            [
                "ffmpeg",
                "-nostdin",
                "-v",
                "error",
                "-y",
                "-i",
                args.source / f"{name}.mkv",
                "-an",
                "-vf",
                "fps=30,scale=768:480:flags=lanczos,format=bgra",
                "-c:v",
                "libwebp_anim",
                "-quality",
                "81",
                "-compression_level",
                "5",
                "-loop",
                "0",
                path,
            ],
            check=True,
        )
        print(path.name, path.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
