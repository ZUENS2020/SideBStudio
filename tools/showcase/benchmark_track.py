import shutil
import subprocess

from fixtures import LIB, ROOT

SONG = ROOT / "benchmark" / "Afterglow.mp3"


def prepare():
    SONG.parent.mkdir(exist_ok=True)
    a = next(LIB.glob("01*.mp3"))
    for suf in [".lrc", ".t.lrc"]:
        shutil.copyfile(a.with_suffix(suf), SONG.with_suffix(suf))
    subprocess.run(
        [
            "ffmpeg",
            "-loglevel",
            "error",
            "-y",
            "-i",
            a,
            "-map",
            "0",
            "-af",
            "volume=-68dB",
            "-c:a",
            "libmp3lame",
            "-b:a",
            "192k",
            "-c:v",
            "copy",
            "-id3v2_version",
            "3",
            "-metadata",
            "lyrics=" + a.with_suffix(".lrc").read_text(encoding="utf-8"),
            SONG,
        ],
        check=True,
    )


if __name__ == "__main__":
    prepare()
