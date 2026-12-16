"""Make deterministic original audio, cover art and captions for the Windows demo."""

import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path("out/showcase").resolve()
LIB = ROOT / "After Hours"
TITLES = [
    "Afterglow",
    "Mono Lake",
    "Signal Bloom",
    "Slow Orbit",
    "Soft Focus",
    "Tidal",
    "Sundown",
    "Night Bus",
    "Albedo",
    "Octave",
    "Cobalt",
    "Low Tide",
]
ARTISTS = [
    "Luma",
    "Forma",
    "Yori",
    "Solis",
    "June",
    "Alto",
    "Oro",
    "North Line",
    "Solis",
    "Luma",
    "Forma",
    "Alto",
]


def music():
    rate = 44100
    beat = 0.625
    out = np.zeros((rate * 100, 2), dtype="f")
    rng = np.random.default_rng(80)

    def play(start, note, length, vol, kind, pan=0):
        j = round(start * rate * beat)
        t = np.arange(min(len(out) - j, int(length * rate * beat))) / rate
        if not len(t):
            return
        p = 2 * np.pi * 440 * 2 ** ((note - 69) / 12) * t
        s = np.sin(p)
        if kind == "key":
            s = (
                s
                + 0.24 * np.sin(2 * p + 0.7 * np.sin(p * 3) * np.exp(-t * 8))
                + 0.11 * np.sin(3 * p)
            ) * np.exp(-t * 1.9)
        if kind == "pad":
            s = (s + 0.45 * np.sin(p * 1.004)) * (1 - np.exp(-t * 3)) * 0.55
        if kind == "bass":
            s = (s + 0.18 * np.sin(2 * p)) * np.exp(-t * 1.55)
        if kind == "kick":
            s = np.sin(2 * np.pi * (52 * t - 2 * np.exp(-t * 53))) * np.exp(-t * 14)
        if kind in ("hat", "snare"):
            z = rng.normal(size=len(t) + 1)
            s = np.diff(z) * np.exp(-t * (72 if kind == "hat" else 30))
            if kind == "snare":
                s += np.sin(1170 * t) * np.exp(-t * 27)
        s *= np.minimum(t * 440, 1) * np.minimum((t[-1] - t) * 14, 1) * vol
        out[j : j + len(t)] += s[:, None] * np.sqrt([1 - pan, 1 + pan])

    for bar in range(40):
        b = bar * 4
        chord = [
            [53, 57, 60, 64, 67],
            [52, 55, 59, 62, 67],
            [50, 53, 57, 60, 64],
            [48, 52, 55, 59, 62],
        ][bar % 4]
        for i, n in enumerate(chord):
            play(b + 0.028 * i, n + 12, 4.6, 0.041, "pad", i * 0.35 - 0.7)
            play(b + 0.035 * i, n, 3.4, 0.091, "key", 0.38 - i * 0.19)
        for i in [0, 1.75, 2.5]:
            play(b + i, chord[0] - 12, 1.45, 0.24, "bass")
        for i, k in enumerate(
            [[4, 2, 3, 1], [3, 1, 2, 0], [2, 4, 3, 2], [2, 1, 0, 3]][bar % 4]
        ):
            if (bar + i) % 7:
                play(
                    b + [0.5, 1.25, 2.5, 3.25][i],
                    chord[k] + 12,
                    1.6,
                    0.103,
                    "key",
                    0.15,
                )
        for i in [0, 2, 2.75]:
            play(b + i, 1, 0.75, 0.32, "kick")
        for i in [1, 3]:
            play(b + i, 1, 0.42, 0.062, "snare", -0.14)
        for i in range(8):
            play(b + i * 0.5, 1, 0.15, 0.011 + 0.018 * (i % 2), "hat", 0.4)
    for sec in [0.3125, 0.625]:
        d = int(rate * sec)
        out[d:] += out[:-d, ::-1] * 0.115
    out[-rate * 2 :] *= np.linspace(1, 0, rate * 2)[:, None]
    subprocess.run(
        [
            "ffmpeg",
            "-loglevel",
            "error",
            "-y",
            "-f",
            "f32le",
            "-ar",
            "44100",
            "-ac",
            "2",
            "-i",
            "-",
            "-c:a",
            "flac",
            ROOT / "loop.flac",
        ],
        input=out.tobytes(),
        check=True,
    )


def cover(i):
    rng = np.random.default_rng(759 + i)
    y, x = np.mgrid[:750, :750] / 750
    a, b, c, d = [
        [tuple(bytes.fromhex(t)) for t in row.split()]
        for row in [
            "241037 a62a61 ff7666 ffe6a3",
            "0e2443 167c9a 74d7d2 fcf4c5",
            "142328 355138 b2dd53 eef4bc",
            "251459 5240c7 9a90ff f3eefe",
            "6a153b e56b80 f8a5a2 ffeabc",
            "092c57 0956d9 73bdee fdf9dc",
            "5c1e10 ea4214 ffaa0a fbf7c9",
            "101526 33344b ca5030 f9c84d",
            "171437 4664ae c4c9e5 f5e7e2",
            "200e24 e5302a ef8285 ffe6bf",
            "061761 224bd0 6297f4 e4e7ec",
            "13353d 21856a ebea9e fdf1ca",
        ]
    ][i]
    r = np.hypot(x - 0.5, y - 0.46)
    angle = np.arctan2(y - 0.46, x - 0.5)
    if i in (0, 1, 6, 11):
        v = 2.7 * y + 0.12 * np.sin(x * 4)
        v = np.where(r < (0.24 if i == 0 else 0.18), 1 - 0.44 * r, v)
        for k in range(8):
            ridge = (
                0.49
                + 0.058 * k
                + 0.086 * np.sin(4 * x + i + k * 1.23)
                + 0.026 * np.sin(x * 11 + k)
                + 0.008 * np.sin(x * 33 + i)
            )
            v = np.where(y > ridge, 0.80 - 0.107 * k + 0.1 * (y - ridge), v)
        if i in (1, 11):
            v = np.where(
                y > 0.65,
                0.32
                + 0.5 * np.exp(-abs(x - 0.52) * 6) * rng.random(y.shape)
                + 0.09 * np.sin(y * 470),
                v,
            )
    elif i in (2, 4, 10):
        t = (
            r
            + 0.054 * np.sin(angle * (6 + i % 5) + 8 * r)
            + 0.07 * np.sin(angle * 3 - 8 * r)
        )
        v = (
            0.1
            + 0.76 * np.exp(-9 * t * t) * (0.55 + 0.45 * np.cos(53 * t))
            + 0.16 * np.cos(7 * angle + 7 * r)
        )
    elif i in (3, 8):
        v = 0.08 + 0.48 * x + 0.4 * y
        for k in range(7):
            z = np.hypot(x - 0.5 + 0.026 * k, y - 0.47 + 0.013 * k)
            v = np.where(
                z < 0.39 - 0.04 * k,
                0.1 + 0.87 * np.mod(3 * z + angle / 6.29 + 0.14 * k, 1),
                v,
            )
    else:
        v = 0.16 + 0.76 * np.mod(y + 0.24 * np.sin(5 * x + 4 * y + i), 0.135) / 0.135
        v = np.where(r < 0.248, 1 - v, v)
    v = np.clip(v + rng.normal(0, 0.022, v.shape), 0, 1)
    pix = np.stack(
        [np.interp(v, [0, 0.4, 0.77, 1], ch) for ch in zip(a, b, c, d)], axis=2
    ).astype("uint8")
    im = Image.fromarray(pix)
    draw = ImageDraw.Draw(im)
    font = lambda f, n: ImageFont.truetype("C:/Windows/Fonts/" + f + ".ttf", n)
    draw.text(
        (40, 39),
        "SB    /    " + str(i + 1).zfill(2),
        font=font("arialbd", 18),
        fill="white",
    )
    draw.text(
        (708, 39),
        ARTISTS[i].upper(),
        font=font("arialbd", 18),
        fill="white",
        anchor="ra",
    )
    if i in (0, 1, 6, 11):
        draw.text(
            (375, 620),
            TITLES[i],
            font=font("georgiai", 86),
            anchor="mm",
            fill="#fff6e8",
        )
    else:
        draw.text(
            (34, 610),
            TITLES[i].upper(),
            font=font("arialbd", 74 if len(TITLES[i]) < 11 else 65),
            fill="white",
        )
    im.save(ROOT / "art.jpg", quality=94)


def build():
    LIB.mkdir(exist_ok=True, parents=True)
    music()
    lines = [
        "Leave the window open",
        "Let the evening in",
        "A little of the sunlight",
        "Still beneath my skin",
        "We can take the long way",
        "Past the corner store",
        "Till the city fades to blue",
        "And the neon starts to pour",
        "Hold the light a little longer",
        "Let the last train go",
        "Somewhere in the afterglow",
        "We are moving slow",
    ]
    translations = [
        "留一扇窗",
        "让暮色进来",
        "一小片日光",
        "还藏在我的皮肤下",
        "我们绕一点路吧",
        "经过街角的小店",
        "等城市慢慢变蓝",
        "等霓虹倾泻下来",
        "让光再停留一会儿",
        "让末班车开走",
        "在晚霞的某一处",
        "我们放慢脚步",
    ]
    for i, title in enumerate(TITLES):
        cover(i)
        file = LIB / (f"{i + 1:02} " + title + ".mp3")
        subprocess.run(
            [
                "ffmpeg",
                "-loglevel",
                "error",
                "-y",
                "-i",
                ROOT / "loop.flac",
                "-i",
                ROOT / "art.jpg",
                "-map",
                "0:a",
                "-map",
                "1:v",
                "-c:a",
                "libmp3lame",
                "-b:a",
                "192k",
                "-c:v",
                "copy",
                "-disposition:v",
                "attached_pic",
                "-metadata",
                "title=" + title,
                "-metadata",
                "album=" + title,
                "-metadata",
                "artist=" + ARTISTS[i],
                file,
            ],
            check=True,
        )
        for suf, txt in [(".lrc", lines), (".t.lrc", translations)]:
            file.with_suffix(suf).write_text(
                "".join(
                    f"[{int(t // 60):02}:{t % 60:05.2f}]" + txt[j % len(txt)] + "\n"
                    for j in range(40)
                    if (t := j * 2.5) >= 0
                ),
                encoding="utf-8",
            )


if __name__ == "__main__":
    build()
