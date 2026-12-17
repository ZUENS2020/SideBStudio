"""Render the Side B header and performance table from portable CSV data."""

import csv
import math
import re
import statistics as stats
from pathlib import Path

docs = Path("docs")
base = docs / "performance"
media = docs / "media"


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
        "WINDOWS    /    X64",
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


rows = list(csv.DictReader((base / "samples.csv").open(encoding="utf8")))
log = (base / "frames.txt").read_text(encoding="utf8")
assert "skia backend opengl" in log.lower()
for scene, count in (("home", 40), ("playing", 300), ("return", 50)):
    group = [r for r in rows if r["phase"] == scene]
    assert len(group) == count and abs(float(group[-1]["seconds"]) - count/5) < 1
playing = [r for r in rows if r["phase"] == "playing"]
stable = playing[-150:]
frames = [int(v) for v in re.findall(r"second: ([0-9]+)", log.split("\nplaying\n")[1].split("\nreturn\n")[0])]
assert len(frames) >= 58
fps = stats.mean(frames[-30:])


def values(key, records=stable):
    return [float(r[key]) for r in records]


def update(path, text):
    begin, _, end = path.read_text(encoding="utf8").split("<!-- qhd -->")
    path.write_bytes((begin + "<!-- qhd -->\n" + text + "\n<!-- qhd -->" + end).encode())


peak = max(values("private_ws_MiB", playing))
summary = f"""**2560 × 1440 · 120 FPS 上限 · Windows x64**

| 渲染帧率 | CPU | GPU 最忙引擎 | 私有工作集 |
|:---:|:---:|:---:|:---:|
| **{fps:.1f} FPS** | **{stats.mean(values("cpu_pct")):.2f}%** | **{stats.mean(values("gpu_engine_pct")):.2f}%** | **{stats.median(values("private_ws_MiB")):.1f} MiB** |

隔离桌面播放双语歌词 60 秒，表中取后 30 秒。内存为中位数，其余为均值。展开和播放期间的内存峰值为 {peak:.1f} MiB，返回首页时为 {max(values("interval_peak_MiB", [row for row in rows if row["phase"] == "return"])):.1f} MiB。[测试环境、采样方法与原始记录 →](docs/performance/README.md)"""
update(docs.parent / "README.md", summary)
detail = [
    "| 播放后 30 秒 | 平均值 | 中位数 | 最高采样值 |",
    "|---|---:|---:|---:|",
]
for key, label in [
    ("private_ws_MiB", "进程树私有工作集 · MiB"),
    ("rss_MiB", "进程树总工作集 · MiB"),
    ("commit_MiB", "进程树私有提交量 · MiB"),
    ("cpu_pct", "CPU · %"),
    ("gpu_engine_pct", "最忙 GPU 引擎 · %"),
    ("dedicated_MiB", "专用显存 · MiB"),
    ("shared_MiB", "共享 GPU 内存 · MiB"),
    (None, "渲染帧率 · FPS"),
]:
    v = values(key) if key else frames[-30:]
    detail.append(f"| {label} | {stats.mean(v):.2f} | {stats.median(v):.2f} | {max(v):.2f} |")
detail += ["", f"从展开播放页开始计时，60 秒内的私有工作集采样峰值为 **{peak:.1f} MiB**。"]
detail += [
    "",
    "| 完整阶段 | 私有工作集中位数 | 采样峰值 | ≥ 80 MiB 的采样区间数 |",
    "|---|---:|---:|---:|",
]
for scene, label in [("home", "首页播放"), ("playing", "展开与动态播放"), ("return", "收起与返回首页")]:
    v = values("private_ws_MiB", [r for r in rows if r["phase"] == scene])
    peaks = values("interval_peak_MiB", [r for r in rows if r["phase"] == scene])
    detail.append(
        f"| {label} | {stats.median(v):.2f} MiB | {max(peaks):.2f} MiB | {sum(x >= 80 for x in peaks)} / {len(v)} |"
    )
update(base / "README.md", "\n".join(detail))
