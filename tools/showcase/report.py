"""Render the Side B header and performance table from portable CSV data."""

import csv
import math
import statistics as stats
from pathlib import Path

docs = Path("docs")
base = docs / "performance"
media = docs / "media"
rows = list(csv.DictReader((base / "samples.csv").open(encoding="utf8")))


def m(app, scene, key):
    v = [float(r[key]) for r in rows if r["app"] == app and r["scene"] == scene]
    assert len(v) == 20
    return stats.median(v)


def svg(height):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="{height}" viewBox="0 0 1080 {height}" font-family="Inter, Arial, Microsoft YaHei, sans-serif">'


def text(x, y, string, size=24, color="#20202a", weight=500, extra=""):
    return f'<text x="{x}" y="{y}" fill="{color}" font-size="{size}" font-weight="{weight}" {extra}>{string}</text>'


hero = (
    svg(275)
    + """<defs><linearGradient id="sky" x2="1" y2="0.25"><stop stop-color="#1d1127"/><stop offset=".51" stop-color="#531333"/><stop offset="1" stop-color="#ff5065"/></linearGradient><linearGradient id="line" x2="0" y2="1"><stop stop-color="#ffdd9e"/><stop offset="1" stop-color="#ff6981"/></linearGradient></defs><rect width="1080" height="275" rx="32" fill="url(#sky)"/>"""
)
hero += (
    text(56, 125, "Side B", 89, "white", 750, 'letter-spacing="-4"')
    + text(60, 187, "轻快的本地音乐播放器", 28, "#ffebeb", 550)
    + text(
        61,
        230,
        "WINDOWS    /    macOS    /    LINUX",
        16,
        "#ffc5cf",
        600,
        'letter-spacing="2"',
    )
)
for i in range(66):
    x = 470 + i * 8.5
    a = 8 + 84 * math.sin(math.pi * i / 66) ** 1.6 * (
        0.62 + 0.38 * math.sin(i * 0.22)
    ) * (0.35 + 0.65 * abs(math.sin(i * 0.75)))
    y = 137 + 27 * math.sin(i * 0.125)
    hero += f'<rect x="{x}" y="{y - a:.1f}" width="5" height="{2 * a:.1f}" rx="2.5" fill="url(#line)"/>'
(media / "header.svg").write_text(hero + "</svg>", encoding="utf8")

parts = ["## 播放时的资源占用", "", "|指标|双语歌词播放|最小化播放|", "|---|---:|---:|"]
for key, label in [
    ("uss_MiB", "独占驻留内存 · MiB"),
    ("rss_MiB", "总驻留内存 · MiB"),
    ("commit_MiB", "私有提交 · MiB"),
    ("cpu_pct", "CPU · %"),
    ("gpu_engine_pct", "GPU 最忙引擎 · %"),
    ("dedicated_MiB", "专用显存 · MiB"),
    ("shared_MiB", "共享显存 · MiB"),
    ("threads", "线程"),
    ("handles", "句柄"),
    ("read_KiBs", "读取 · KiB/s"),
    ("write_KiBs", "写入 · KiB/s"),
    ("system_cpu_pct", "整机 CPU · %"),
    ("cpu_package_W", "整机 CPU 封装 · W"),
    ("gpu_board_W", "整机 GPU 板卡 · W"),
]:
    values = [m("Side B", scene, key) for scene in ("lyrics", "minimized")]
    parts.append(f"|{label}|{values[0]:.2f}|{values[1]:.2f}|")
parts.append("")
p = base / "README.md"
before, after = p.read_text(encoding="utf8").split("<!-- metrics -->")[::2]
p.write_text(
    before + "<!-- metrics -->\n" + "\n".join(parts) + "\n<!-- metrics -->" + after,
    encoding="utf8",
)
