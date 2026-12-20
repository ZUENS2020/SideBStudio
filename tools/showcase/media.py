"""Build the README using only the recorded, unmodified Windows player."""

import argparse
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
MEDIA = HERE.parents[1] / "docs/media"


def encode(*args):
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-y", *args], check=True)


def webp(path, *, quality=81):
    return [
        "-an", "-c:v", "libwebp_anim", "-quality", str(quality), "-compression_level", "5",
        "-loop", "0", path,
    ]


def cover(browser, source, output, stem, width, height, scale):
    """Use the same CSS geometry for the still, background and rounded video mask."""
    page = browser.new_page(viewport={"width": width, "height": height}, device_scale_factor=scale)
    page.goto((HERE / "banner.html").as_uri())
    page.evaluate("document.fonts.ready")
    page.evaluate("Promise.all(Array.from(document.images, i => i.decode()))")
    window = page.locator("main")
    bounds = window.bounding_box()
    x, y, w, h = [int(bounds[k] * scale) for k in ("x", "y", "width", "height")]
    assert w * 5 == h * 8 and x + w <= width * scale and y + h <= height * scale
    page.screenshot(path=output / f"{stem}.png")
    with TemporaryDirectory() as temp:
        plate, mask = Path(temp) / "surface.png", Path(temp) / "mask.png"
        page.add_style_tag(content="main img {visibility:hidden}")
        page.screenshot(path=plate)
        page.add_style_tag(content="body{background:black} body>:not(main){display:none} main{box-shadow:none}")
        window.screenshot(path=mask)
        page.close()
        # Only the pixels inside the player move. Keep the recording's timing.
        graph = (
            f"[0:v]fps=30,scale={w}:{h}:flags=lanczos,format=rgb24[client];"
            "[1:v]format=gray[mask];[client][mask]alphamerge[rounded];"
            f"[2:v][rounded]overlay={x}:{y}:format=rgb:shortest=1,format=bgra"
        )
        encode(
            "-i", source / "playback.mkv", "-i", mask, "-loop", "1", "-framerate", "30",
            "-i", plate, "-filter_complex", graph, *webp(output / f"{stem}.webp")
        )


def cover_wall(session, out):
    """Cut at the return to Home so the loop shows the library only once."""
    encode(
        "-i", session / "film/film.mp4", "-t", "9.55",
        "-vf", "fps=24,scale=800:450:flags=lanczos,format=bgra",
        *webp(out / "wall.webp", quality=72),
    )
    encode(
        "-i", session / "hover/hover.png", "-frames:v", "1",
        "-vf", "scale=1920:1080:flags=lanczos", "-c:v", "libwebp",
        "-quality", "93", "-compression_level", "6", out / "wall-still.webp",
    )


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("source", type=Path, help="Reviewed demo session captured by record.py")
    cli.add_argument("--wall", type=Path, help="Output of wall.py --modes hover film")
    cli.add_argument("--output", type=Path, default=MEDIA)
    args = cli.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    if args.wall:
        cover_wall(args.wall, out)
    for name in ("home", "lyrics", "mini", "up-next", "plugin", "extensions"):
        shutil.copyfile(args.source / f"{name}.png", out / f"{name}.png")
    encode(
        "-sseof", "-0.15", "-i", args.source / "switch.mkv",
        "-frames:v", "1", out / "slow-orbit.png",
    )
    with sync_playwright() as tools:
        browser = tools.chromium.launch(channel="chrome", headless=True)
        try:
            cover(browser, args.source, out, "side-b", 1040, 460, 1.5)
            cover(browser, args.source, out, "side-b-mobile", 440, 424, 2)
        finally:
            browser.close()
    for name in ("switch", "theme"):
        encode(
            "-i", args.source / f"{name}.mkv", "-vf", "fps=30,scale=896:560:flags=lanczos,format=bgra",
            *webp(out / f"{name}.webp"),
        )


if __name__ == "__main__":
    main()
