"""Draw the playback samples directly as an accessible, dependency-free SVG."""

from math import ceil
from pathlib import Path


def render(metrics, traces, mobile=False):
    width, columns, top = (440, 2, 253) if mobile else (1000, 4, 157)
    left, right, bottom = 48, width - 30, top + 146
    height = bottom + 43
    labels = ["平均渲染帧率", "私有工作集中位数", "平均 CPU", "平均 GPU  ·  最忙引擎"]
    summary = "，".join(f"{label} {value}" for label, value in zip(labels, metrics, strict=True))
    maximum = 20 * ceil(max(map(max, traces)) / 20)
    markup = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" role="img">',
        f"<title>{summary}</title>",
        "<desc>三次播放过程的私有工作集。第 8 秒展开播放页，第 68 秒返回曲库。</desc>",
        """<style>
        text { font: 15px Arial, "Microsoft YaHei", sans-serif; fill:#495462 }
        .n { font-size:36px; font-weight:700; letter-spacing:-1px; fill:#15191e }
        .unit { font-size:19px; letter-spacing:0 }
        .paper { fill:#f5f7f9 } .guide { stroke:#d5dbe1 }
        @media (prefers-color-scheme: dark) {
          .paper { fill:#191f26 } text { fill:#bec8d4 } .n { fill:#fafafa } .guide { stroke:#414851 }
        }
        </style>""",
        f'<rect class="paper" width="{width}" height="{height}" rx="20"/>',
    ]

    def text(x, y, content, align="middle", style=""):
        markup.append(f'<text x="{x:.1f}" y="{y}" text-anchor="{align}" class="{style}">{content}</text>')

    for i, (label, value) in enumerate(zip(labels, metrics, strict=True)):
        cx = width * (i % columns + 0.5) / columns
        cy = 56 + 96 * (i // columns)
        number, _, unit = value.partition(" ")
        text(cx, cy, f'{number}<tspan class="unit"> {unit}</tspan>', style="n")
        text(cx, cy + 28, label)

    def x(second):
        return left + (right - left) * second / 78

    def y(mib):
        return bottom - (bottom - top) * mib / maximum

    text(left, top - 23, "私有工作集  /  MiB", "start")
    text(right, top - 23, "三轮实测", "end")
    markup.append(f'<rect x="{x(8):.1f}" y="{top}" width="{x(68)-x(8):.1f}" height="{bottom-top}" fill="#ed2351" opacity=".06"/>')
    for mib in range(0, maximum + 1, 20):
        text(left - 10, round(y(mib)) + 5, mib, "end")
        markup.append(f'<path d="M{left} {y(mib):.1f}H{right}" class="guide"/>')
    for t, label in [(0, "0 s"), (8, "展开"), (68, "返回"), (78, "78 s")]:
        text(x(t), bottom + 25, label)
        if t in (8, 68):
            markup.append(f'<path d="M{x(t):.1f} {top}V{bottom}" stroke="#9098a2" stroke-dasharray="4 4"/>')
    for series, color in zip(traces, ["#5885c8", "#fc8c42", "#ec2154"], strict=True):
        # 5 samples per second, aligned to the three recorded phases.
        points = " ".join(f"{x(i/5):.1f},{y(v):.1f}" for i, v in enumerate(series, start=1))
        markup.append(f'<polyline points="{points}" stroke="{color}" stroke-width="2" fill="none" stroke-linejoin="round"/>')
    markup.append("</svg>")
    destination = Path("docs/media") / ("playback-mobile.svg" if mobile else "playback.svg")
    destination.write_text("\n".join(markup) + "\n", encoding="utf-8")
    return summary
