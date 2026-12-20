"""Validate the published samples and rebuild the chart and measurement tables."""

import csv
import re
from itertools import groupby
from pathlib import Path
from statistics import mean, median

import chart
from wall import motion_samples, zoom_samples

BASE = Path("docs/performance/v2.2.0")
BUILD = "2d2bca12e102f6c15a2f88570fadcb8d40ff968ad0f5fea7416b4aa9ce07fd23"
METRICS = {
    "private_ws_MiB": "私有工作集 · MiB",
    "rss_MiB": "总工作集 · MiB",
    "commit_MiB": "私有提交量 · MiB",
    "cpu_pct": "CPU · %",
    "gpu_engine_pct": "GPU 最忙引擎 · %",
    "dedicated_MiB": "专用显存 · MiB",
    "shared_MiB": "共享显存 · MiB",
}


def read_rows(name, filename):
    folder = BASE / name
    assert (folder / "build.sha256").read_text().strip() == BUILD, name
    with (folder / filename).open(newline="", encoding="utf-8") as file:
        return list(csv.DictReader(file))


def recording(name, expected):
    rows = read_rows(name, "samples.csv")
    phases = [(key, list(chunk)) for key, chunk in groupby(rows, lambda r: r["phase"])]
    trace = (BASE / name / "frames.txt").read_text(encoding="utf-8")
    assert "skia backend opengl" in trace and "audio stream error" not in trace
    assert trace.count("audio session active") == len(expected)
    assert [key for key, _ in phases] == re.findall(r"^(home|wall|playing|return)$", trace, re.MULTILINE)
    assert all(int(row["processes"]) == 1 for row in rows)
    for (key, block), (label, seconds) in zip(phases, expected, strict=True):
        assert key == label and len(block) == 5 * seconds, name
        assert abs(float(block[-1]["seconds"]) - seconds) < 1
    return rows, trace


def playback(name, *, cycles=1):
    duration, back, stable = (60, 10, 30) if cycles == 1 else (18, 7, 10)
    expected = [("home", 8)] + [("playing", duration), ("return", back)] * cycles
    rows, trace = recording(name, expected)
    frames = []
    for part in trace.split("\nplaying\n")[1:]:
        fps = list(map(int, re.findall(r"second: (\d+)", part.partition("\nreturn\n")[0])))
        assert len(fps) >= duration - 2
        frames.append(fps[-stable:])
    return rows, frames


def values(rows, key):
    return [float(row[key]) for row in rows]


def table(header, rows):
    out = ["| " + " | ".join(header) + " |", "|---|" + "---:|" * (len(header) - 1)]
    out.extend("| " + " | ".join(row) + " |" for row in rows)
    return "\n".join(out)


def replace(path, name, content):
    text = path.read_text(encoding="utf8")
    before, body = text.split(f"<!-- {name} -->\n")
    _, after = body.split(f"<!-- /{name} -->")
    updated = f"{before}<!-- {name} -->\n{content}\n<!-- /{name} -->{after}"
    if updated != text:
        path.write_text(updated, encoding="utf8")


def profile(label, steady, fps, back):
    return [
        label,
        f"{mean(fps):.2f}",
        f"{mean(values(steady, 'cpu_pct')):.2f}%",
        f"{mean(values(steady, 'gpu_engine_pct')):.2f}%",
        f"{median(values(steady, 'private_ws_MiB')):.2f}",
        f"{max(values(back, 'interval_peak_MiB')):.2f}",
    ]


def wall_memory():
    phases = [("home", 8), ("wall", 12), ("return", 10)]
    runs = []
    for i in range(1, 4):
        rows, _ = recording(f"wall/{i}/playback", phases)
        levels = []
        for phase, _ in phases:
            samples = [r for r in rows if r["phase"] == phase]
            levels.append(f"{median(values(samples[-25:], 'private_ws_MiB')):.2f}")
        runs.append([f"第 {i} 轮", *levels])
    return table(["轮次", "主页", "封面墙", "返回主页"], runs)


def wall_table():
    rows = []
    for i in range(1, 4):
        root = BASE / "wall" / str(i)
        for mode in ("pan", "zoom"):
            assert (root / mode / "viewport.csv").read_text().strip() == "2560,1440"
        motion = {name: fps for name, fps, _ in motion_samples(root / "pan")}
        zooms = list(zoom_samples(root / "zoom"))
        assert [z.ticks for z in zooms] == [1, 6, 1]
        focus = zooms[1]
        assert focus.before < focus.final == 640
        rows.append([
            f"第 {i} 轮",
            *(f"{motion[name]:.1f}" for name in ("pan", "zoom", "dense")),
            f"{focus.ready_ms:.1f} ms",
            f"{focus.after_ms:.1f} ms",
        ])
    return table(["轮次", "普通拖动", "快速缩小", "密集拖动", "焦点封面就绪", "滚动结束后等待"], rows)


def main():
    runs, samples, steady, rates, traces = [], [], [], [], []
    labels = {"home": "首页播放", "playing": "展开与播放", "return": "收起与返回首页"}
    for i in range(1, 5):
        name = f"default-{i}" if i <= 3 else "extensions"
        rows, (fps,) = playback(name)
        tail = [r for r in rows if r["phase"] == "playing"][-150:]
        back = [r for r in rows if r["phase"] == "return"]
        runs.append(profile(f"基础 · {i}" if i <= 3 else "扩展 · 1", tail, fps, back))
        if i <= 3:
            samples.extend(rows)
            steady.extend(tail)
            rates.extend(fps)
            traces.append(values(rows, "private_ws_MiB"))
    resources = {label: values(steady, key) for key, label in METRICS.items()}
    resources["渲染帧率 · FPS"] = rates
    stats = table(
        ["稳定播放", "平均值", "中位数", "采样最高值"],
        [
            [key, f"{mean(xs):.2f}", f"{median(xs):.2f}", f"{max(xs):.2f}"]
            for key, xs in resources.items()
        ],
    )
    stages = []
    for key, label in labels.items():
        block = [r for r in samples if r["phase"] == key]
        stages.append(
            [
                label,
                str(len(block)),
                f"{median(values(block, 'private_ws_MiB')):.2f}",
                f"{max(values(block, 'interval_peak_MiB')):.2f}",
            ]
        )
    history, frames = playback("transitions", cycles=3)
    groups = [list(rows) for _, rows in groupby(history, lambda r: r["phase"])][1:]
    repeat = [
        profile(f"第 {i} 轮", play[-50:], fps, back)
        for i, (play, back, fps) in enumerate(
            zip(groups[::2], groups[1::2], frames, strict=True), 1
        )
    ]

    launches = read_rows("startup", "runs.csv")
    startup = []
    assert len(launches) == 39
    for name, label in [
        ("empty", "无插件"),
        ("default", "基础 · 3 个"),
        ("extensions", "扩展 · 7 个"),
    ]:
        group = [r for r in launches if r["variant"] == name]
        assert [int(r["run"]) for r in group] == list(range(13))
        elapsed = values(group[1:], "visible")
        startup.append(
            [
                label,
                f"{median(elapsed):.0f}",
                f"{min(elapsed):.0f}–{max(elapsed):.0f}",
                f"{median(values(group[1:], 'responsive')):.0f}",
            ]
        )

    header = ["配置", "FPS", "CPU", "GPU", "播放中位数", "返回峰值"]
    report = BASE.parent / "README.md"
    replace(report, "wall-memory", wall_memory())
    replace(report, "wall", wall_table())
    replace(report, "resources", stats)
    replace(report, "stages", table(["阶段", "采样数", "中位数", "峰值"], stages))
    replace(report, "runs", table(header, runs))
    replace(report, "cycles", table(["轮次", *header[1:]], repeat))
    replace(report, "startup", table(["配置", "可见中位数", "可见范围", "响应中位数"], startup))

    top = profile("", steady, rates, [r for r in samples if r["phase"] == "return"])
    metrics = [f"{top[1]} FPS", f"{top[4]} MiB", top[2], top[3]]
    summary = chart.render(metrics, traces)
    chart.render(metrics, traces, mobile=True)
    replace(
        Path("README.md"),
        "qhd",
        '<p align="center">\n<a href="docs/performance/README.md"><picture>\n'
        '  <source media="(max-width: 600px)" srcset="docs/media/playback-mobile.svg">\n'
        f'  <img src="docs/media/playback.svg" width="100%" alt="{summary}">\n'
        '</picture></a>\n</p>\n\n'
        f'已有曲库预热后，启动到窗口可见的中位数为 **{startup[1][1]} ms**。'
        f'启用 7 个插件时为 **{startup[2][1]} ms**。',
    )
    print(summary)


if __name__ == "__main__":
    main()
