"""Synthetic SQLite write costs. No player profile or network access."""
import json
import sqlite3
import statistics
import tempfile
import time
from contextlib import closing
from pathlib import Path


def run(path, size, mode):
    with closing(sqlite3.connect(path)) as db:
        journal = "delete" if mode == "session" else "wal"
        if db.execute(f"PRAGMA journal_mode={journal}").fetchone()[0] != journal:
            raise RuntimeError("Requested journal mode unavailable")
        db.execute("PRAGMA synchronous=FULL")
        db.executescript("""
            CREATE TABLE kv(k TEXT PRIMARY KEY, v TEXT NOT NULL);
            CREATE TABLE favorite(mount TEXT, track TEXT, liked INTEGER,
                                  PRIMARY KEY(mount,track));
            CREATE TABLE pending(id INTEGER PRIMARY KEY, payload TEXT);
        """)
        session = dict(queue=list(range(size)), history=list(range(500)),
                       lists={"fav": list(range(size // 10))})
        with db:
            db.executemany("INSERT INTO favorite VALUES('a',?,1)",
                           ((str(i),) for i in session["lists"]["fav"]))
        samples = []
        for i in range(110):
            start = time.perf_counter_ns()
            with db:
                if mode.startswith("session"):
                    session["lists"]["fav"].append(size + i)
                    db.execute("INSERT OR REPLACE INTO kv VALUES('session',?)",
                               (json.dumps(session, separators=(",", ":")),))
                else:
                    track = str(size + i)
                    db.execute("INSERT INTO favorite VALUES('a',?,1)", (track,))
                    if mode == "sync":
                        change = dict(mount="a", target=track, liked=True, op=i)
                        db.execute("INSERT INTO pending(payload) VALUES(?)",
                                   (json.dumps(change),))
            if i >= 10:
                samples.append((time.perf_counter_ns() - start) / 1e6)
        return samples


if __name__ == "__main__":
    print("SQLite", sqlite3.sqlite_version, "milliseconds, median/p95/p99/max")
    modes = ["session", "session_wal", "local", "sync"]
    with tempfile.TemporaryDirectory(dir=Path(__file__).resolve().parents[1]) as folder:
        for size in (1000, 100000):
            results = {mode: [] for mode in modes}
            for r in range(len(modes)):
                for mode in modes[r:] + modes[:r]:
                    path = Path(folder) / f"{size}-{r}-{mode}.sqlite"
                    results[mode].extend(run(path, size, mode))
            for mode, values in results.items():
                pct = statistics.quantiles(values, n=100, method="inclusive")
                print(size, mode, *(f"{v:.3f}" for v in
                      (statistics.median(values), pct[94], pct[98], max(values))))
