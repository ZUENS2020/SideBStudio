"""No screen or device required: feed synthetic QA pixel sequences to the meter."""

import contextlib
import io
import tempfile
import unittest
from pathlib import Path

from listen_probe import composition
from verify_release import require_shipping_player


class MeterTests(unittest.TestCase):
    def trace(self, hz, duration, skip=()):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        dst = Path(directory.name)
        (dst / "draws.csv").write_text("0,begin,0\n")
        marks = []
        # Before the active counter, a changing background can hit a
        # perfectly valid colour. It must not bias the measured span.
        read = ["2.50,2346,1\n", "2.51,2104,1\n"]
        for index in range(hz * duration):
            ts = round(1_300_000 + index * 1_000_000 / hz)
            marks.append(f"{ts},{index}\n")
            if index not in skip:
                read.append(f"{2 + ts / 1_000_000},{index % 4096},1\n")
        (dst / "tiles.csv").write_text("".join(marks))
        (dst / "composed.csv").write_text("".join(read))
        return dst

    def test_counter_wrap_and_missing_frames(self):
        with contextlib.redirect_stdout(io.StringIO()):
            out = composition(self.trace(400, 16, {1300, 1301, 4096}), 12000)
        self.assertEqual(len(out), 4797)
        self.assertEqual(out[0][1], 520)
        self.assertEqual(out[-1][1], 5319)
        self.assertEqual(len({i for t, i, n in out}), len(out))

    def test_short_capture_is_rejected(self):
        with self.assertRaises(RuntimeError):
            composition(self.trace(200, 6), 12000)

    def test_release_blocks_test_builds(self):
        for marker in ("SIDEB_DESKTOP_METER", "--view-test", "SIDEB_GPU_PREVIEW"):
            for enc in ("ascii", "utf-16-le"):
                with self.assertRaises(ValueError):
                    require_shipping_player(b"prefix" + marker.encode(enc) + b"suffix")
        require_shipping_player(b"Side B")


if __name__ == "__main__":
    unittest.main()
