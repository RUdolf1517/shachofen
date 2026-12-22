"""Regression tests for collectors. No real fuzz time is credited here."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from check_candidate import stream_sample
from adapter_manifest import check
import measurement_report


class Collectors(unittest.TestCase):
    def test_executable(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            (root / "bin").mkdir()
            for exe in (root / "fixture", root / "bin/fixture"):
                exe.touch(mode=0o755)
            from contextlib import chdir
            with chdir(root), patch.dict(os.environ, PATH=str(root / "bin")):
                self.assertEqual(measurement_report.executable("fixture"), root / "bin/fixture")
                self.assertEqual(measurement_report.executable("./fixture"), root / "fixture")
                with self.assertRaises(ValueError):
                    measurement_report.executable("missing")

    def test_profiles(self):
        from measure_profiles import preflight
        report = (b"draft=0x89 cipher=1 parity=0 compression=zstd chunk_size=65536\n"
                  b"authenticated=data repaired=[]\n")
        for data in (b"demo", report):
            with patch("subprocess.check_output", side_effect=[b"demo", data]):
                with self.assertRaises(ValueError):
                    preflight("fixture", "0x8A")
        with patch("subprocess.check_output", side_effect=[b"demo", report]):
            preflight("fixture", "0x89")

    def test_deadline(self):
        for prefix in ("", "os.write(1, b'x')", "os.close(1)"):
            code = f"import os,time\n{prefix}\ntime.sleep(30)"
            command = [sys.executable, "-c", code]
            with subprocess.Popen(command, stdout=subprocess.PIPE) as child:
                with patch("check_candidate.subprocess.Popen", return_value=child):
                    with self.assertRaisesRegex(TimeoutError, "decode stream timed out"):
                        stream_sample(command, "decode", b"x", timeout=0.25)
                self.assertIsNotNone(child.returncode)

    def test_assessment(self):
        import argparse
        import json
        with tempfile.TemporaryDirectory() as work:
            args = argparse.Namespace(binary=sys.executable, report=Path(work)/"test.json", reference=True)
            with patch.dict(os.environ, GITHUB_ACTIONS="true"):
                measurement_report.save(args, "startup", {}, True)
                self.assertEqual(json.loads(args.report.read_text())["status"], "unassessed")
            with patch.dict(os.environ, GITHUB_ACTIONS=""):
                with self.assertRaises(SystemExit):
                    measurement_report.save(args, "startup", {}, False)
                self.assertEqual(json.loads(args.report.read_text())["status"], "fail")
                measurement_report.save(args, "startup", {}, True)
                self.assertEqual(json.loads(args.report.read_text())["status"], "pass")

    def test_adapter_manifest(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            for name in ("shachofen-bridge", "shachofen-draft-2.0.0-alfa.tgz",
                         "shachofen_draft-2.0.0a0-py3-none-any.whl"):
                (root / name).write_bytes(b"fixture")
            check(root, create=True)
            check(root)
            bridge = root / "shachofen-bridge"
            bridge.write_bytes(b"changed")
            with self.assertRaises(ValueError):
                check(root)
            bridge.unlink()
            with self.assertRaises(ValueError):
                check(root)

    def test_fuzz_collector(self):
        script = Path(__file__).resolve().with_name("fuzz-review.sh")
        for before, during, explore in [
            ("", "", False), ("source.rs", "", False), ("new.rs", "", False),
            ("Cargo.lock", "", False), ("fuzz/Cargo.lock", "", False),
            ("", "Cargo.lock", False), ("", "fuzz/Cargo.lock", False),
            ("", "new.rs", False), ("", "source.rs", False), ("source.rs", "", True)
        ]:
            with self.subTest(before=before, during=during, explore=explore), tempfile.TemporaryDirectory() as work:
                root = Path(work)
                (root / "fuzz").mkdir()
                (root / ".gitignore").write_text("/target/\n")
                for f in ("source.rs", "Cargo.lock", "fuzz/Cargo.lock"):
                    (root / f).write_text("initial")
                for name in ("cargo", "rustc"):
                    tool = root / name
                    tool.write_text("""#!/bin/bash
if [[ $3 == run ]]; then
  if [[ -n $CHANGE ]]; then echo changed >> "$CHANGE"; fi
  echo 'private log'
  echo 'Done 25 runs in 1 second(s)'
  echo 'stat::number_of_executed_units: 25'
else
  echo 'fixture version'
fi
""")
                    tool.chmod(0o755)
                for command in (["init", "-q"], ["add", "."], ["commit", "-qm", "test"]):
                    subprocess.run(["git", "-c", "user.name=Test", "-c", "user.email=t@example.invalid",
                                    "-c", "commit.gpgsign=false", *command], cwd=root, check=True)
                if before:
                    (root / before).write_text("changed")
                flags = [] if explore else ["--evidence"]
                result = subprocess.run(["bash", script, *flags, "ecc", "1"], cwd=root,
                    capture_output=True, env=dict(os.environ, PATH=work+":"+os.environ["PATH"],
                                                  CHANGE=during, GITHUB_OUTPUT=""))
                clean = not before and not during
                self.assertEqual(result.returncode == 0, clean or explore, result.stderr)
                self.assertNotIn(b"private log", result.stdout + result.stderr)
                evidence = list(root.glob("target/review/*/duration.txt"))
                self.assertEqual(len(evidence), int(clean and not explore))
                if clean:
                    meta = evidence[0].with_name("environment.txt").read_text()
                    self.assertIn("initial_corpus_sha256=", meta)
                    self.assertNotIn("private log", meta)


if __name__ == "__main__":
    unittest.main()
