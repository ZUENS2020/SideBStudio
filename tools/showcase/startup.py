"""Time the release with 0, 3 and 7 installed plugins on an isolated Windows desktop."""

import argparse
import csv
import hashlib
from pathlib import Path
from statistics import median

from native_launch import sample
from qhd import desktop


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("stage", type=Path)
    cli.add_argument("extras", type=Path)
    cli.add_argument("output", type=Path)
    args = cli.parse_args()
    target = desktop()
    import session as s

    stage = args.stage.resolve()
    assert len(list(s.LIB.glob("*.mp3"))) == 12
    assert len(list(args.extras.glob("*.sbp"))) == 4
    variants = ["empty", "default", "extensions"]
    shaders = dict.fromkeys(variants)
    rows = []
    args.output.mkdir(parents=True, exist_ok=False)
    digest = hashlib.sha256((stage / "SideB.exe").read_bytes()).hexdigest()
    (args.output / "build.sha256").write_text(digest + "\n")
    with (args.output / "runs.csv").open("w", newline="") as f:
        for run in range(13):
            # Keep warm-up rows. Each configuration occupies each position four times.
            offset = run % len(variants)
            for variant in variants[offset:] + variants[:offset]:
                data, shaders[variant] = sample(
                    s,
                    target,
                    stage,
                    shaders[variant],
                    plugins=() if variant == "empty" else s.DEFAULTS,
                    extras=args.extras if variant == "extensions" else None,
                )
                row = dict(variant=variant, run=run, **data)
                if not rows:
                    writer = csv.DictWriter(f, fieldnames=row)
                    writer.writeheader()
                writer.writerow(row)
                f.flush()
                rows.append(row)
    for variant in variants:
        times = [r["visible"] for r in rows if r["variant"] == variant and r["run"]]
        print(variant, "median visible (ms)", median(times))


if __name__ == "__main__":
    main()
