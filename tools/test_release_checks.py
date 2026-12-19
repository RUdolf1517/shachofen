"""Run with python tools/test_release_checks.py."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from check_draft_compatibility import check
from measure_profiles import run, scratch_sample
from package_candidate import check_architecture


class ReleaseChecks(unittest.TestCase):
    def test_ignored_parity_option(self):
        # This writer always emits 0x87, even when asked for one parity record.
        def fake(args, *, input):
            if args[1] == "inspect":
                return (b"draft=0x87 cipher=1 chunk_size=4096 parity=0 compression=none\n"
                        b"authenticated=data repaired=[]\n")
            return input

        with tempfile.TemporaryDirectory() as work:
            with patch("subprocess.check_output", side_effect=fake):
                with self.assertRaisesRegex(ValueError, "unexpected profile.*'--ecc', '1'"):
                    check("writer", "reader", Path(work) / "key")

    def test_native_headers(self):
        with tempfile.TemporaryDirectory() as work:
            binary = Path(work) / "candidate"
            for system, prefix, machines in [
                ("apple-darwin", b"\xcf\xfa\xed\xfe", (0x01000007, 0x0100000C)),
                ("unknown-linux-musl", b"\x7fELF\x02\x01".ljust(18, b"\0"), (62, 183)),
                ("pc-windows-msvc", b"MZ".ljust(60, b"\0") + b"\x40\0\0\0PE\0\0", (0x8664, 0xAA64)),
            ]:
                for index, machine in enumerate(machines):
                    data = prefix + machine.to_bytes(4, "little")
                    binary.write_bytes(data.ljust(80, b"\0"))
                    targets = ["x86_64-" + system, "aarch64-" + system]
                    check_architecture(binary, targets[index])
                    with self.assertRaises(ValueError):
                        check_architecture(binary, targets[1-index])
                    binary.write_bytes(b"!" + binary.read_bytes()[1:])
                    with self.assertRaises(ValueError):
                        check_architecture(binary, targets[index])

    @unittest.skipUnless(sys.platform == "linux", "requires Linux procfs")
    def test_partial_scan(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            data = root / "data"
            data.write_bytes(b"x" * 8192)
            fd = root / "fd"
            fd.symlink_to(data)
            blocks = data.stat().st_blocks * 512
            self.assertGreater(blocks, 0)
            with patch.object(Path, "iterdir", return_value=[fd, root / "gone", fd]):
                self.assertEqual(scratch_sample(root, root), blocks)
            self.assertIsNone(scratch_sample(root / "vanished", root))
            empty = root / "empty"
            empty.mkdir()
            self.assertEqual(scratch_sample(empty, root), 0)

    @unittest.skipUnless(sys.platform == "linux", "requires Linux procfs")
    @patch("measure_profiles.scratch_sample", return_value=None)
    def test_wait_independent_of_polling(self, _sample):
        with tempfile.TemporaryDirectory() as work:
            with patch("measure_profiles.time.monotonic_ns", side_effect=[100, 123556]):
                elapsed, rss, disk = run(["/bin/true"], work, interval=5)
            self.assertIsNone(disk)
            self.assertEqual(elapsed, 0.000123456)
            self.assertGreaterEqual(rss, 0)
            self.assertLess(run(["/bin/true"], work, interval=5)[0], 2)

    @unittest.skipUnless(sys.platform == "linux", "requires Linux procfs")
    def test_procfs(self):
        cmd = [sys.executable, "-c", "import time; time.sleep(.15)"]
        with tempfile.TemporaryDirectory() as work:
            with patch("measure_profiles.Path.iterdir", side_effect=[PermissionError()] + [[]] * 1000):
                self.assertEqual(run(cmd, work)[2], 0)
            with patch("measure_profiles.os.readlink", side_effect=PermissionError()):
                with self.assertRaises(PermissionError):
                    run(cmd, work)
            with self.assertRaises(subprocess.CalledProcessError):
                run([sys.executable, "-c", "raise SystemExit(7)"], work)


if __name__ == "__main__":
    unittest.main()
