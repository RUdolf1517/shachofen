"""Run with python tools/test_release_checks.py."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from measure_profiles import run
from package_candidate import check_architecture


class ReleaseChecks(unittest.TestCase):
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
