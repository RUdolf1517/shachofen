"""Run with python tools/test_release_checks.py."""
from contextlib import chdir
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from check_draft_compatibility import check
from verify_release import verify
from verify_candidate import verify as verify_candidate
from check_streaming import check as check_stream
from measure_profiles import run, scratch_sample
from package_candidate import check_architecture, check_linkage, digest, verify_binary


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

    @unittest.skipUnless(sys.platform == "linux", "requires Linux ELF tools")
    def test_dynamic_binary_is_not_static_musl(self):
        with self.assertRaisesRegex(ValueError, "statically linked"):
            check_linkage(Path(sys.executable), "x86_64-unknown-linux-musl")

    @unittest.skipUnless(sys.platform == "linux", "native Linux executable")
    def test_stale_and_draft_candidates(self):
        import platform
        binary = Path(sys.executable)
        record = {"target": platform.machine() + "-unknown-linux-gnu",
                  "package": "shachofen-cli", "binary": binary.name,
                  "sha256": digest(binary), "cli_version": "shachofen 2.0.0-alfa format v0 abcdef0"}
        for output in ("shachofen 2.0.0-alfa format v0 0123456",
                       "shachofen 2.0.0-alfa format v0 + experimental v2 abcdef0"):
            with patch("package_candidate.subprocess.check_output", return_value=output):
                with self.assertRaisesRegex(ValueError, "CLI version"):
                    verify_binary(binary, record)
        record["sha256"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "digest"):
            verify_binary(binary, record)

    @patch("verify_release.subprocess.run")
    def test_signed_download_policy(self, cosign):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            asset = root / "example.tar.gz"
            asset.write_bytes(b"fixture")
            manifest = root / "SHA256SUMS"
            line = f"{digest(asset)}  {asset.name}\n"
            manifest.write_text(line)
            (root / "SHA256SUMS.sigstore.json").touch()
            verify(root, "v1.0.0-rc.1")
            self.assertIn("https://github.com/RUdolf1517/shachofen/.github/workflows/"
                          "sign-release.yml@refs/tags/v1.0.0-rc.1", cosign.call_args.args[0])
            self.assertTrue(cosign.call_args.kwargs["check"])
            for invalid in ("", line + line, line.replace("example", "../example")):
                manifest.write_text(invalid)
                with self.assertRaises(ValueError):
                    verify(root, "v1.0.0-rc.1")
            manifest.write_text(line)
            asset.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                verify(root, "v1.0.0-rc.1")
            cosign.side_effect = subprocess.CalledProcessError(1, "cosign")
            with self.assertRaises(subprocess.CalledProcessError):
                verify(root, "v1.0.0-rc.1")

    @unittest.skipUnless(sys.platform == "linux", "requires Linux wait4")
    def test_stream_requires_both_successful_stages(self):
        with tempfile.TemporaryDirectory() as work:
            source = Path(work) / "payload"
            source.write_bytes(b"fixture")
            binary = Path(work) / "codec"
            binary.write_text('#!/bin/sh\ncat "$3"\nif [ "$1" = encode ]; then exit 7; fi\n')
            binary.chmod(0o755)
            with self.assertRaises(subprocess.CalledProcessError) as failure:
                check_stream(binary, source)
            self.assertEqual(failure.exception.returncode, 7)

    def test_stable_preflight(self):
        with tempfile.TemporaryDirectory() as work, chdir(work):
            key = Path(work) / "fixture"
            public = key.with_suffix(".pub")
            subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-f", key], check=True)
            fingerprint = subprocess.check_output(["ssh-keygen", "-lf", public], text=True).split()[1]
            git = ["git", "-c", "user.name=Test", "-c", "user.email=t@example.invalid",
                   "-c", "gpg.format=ssh", "-c", f"user.signingKey={key}"]
            subprocess.run([*git, "init", "-q"], check=True)
            subprocess.run([*git, "commit", "--allow-empty", "-qm", "test"], check=True)
            commit = subprocess.check_output([*git, "rev-parse", "HEAD"], text=True).strip()
            tag = "v1.0.0"
            subprocess.run([*git, "tag", "-s", tag, "-m", "fixture"], check=True)
            root = Path("release")
            root.mkdir()
            asset = root / "example.tgz"
            asset.write_bytes(b"fixture")
            manifest = root / "SHA256SUMS"
            manifest.write_bytes(f"{digest(asset)}  {asset.name}\n".encode())
            subprocess.run(["ssh-keygen", "-Y", "sign", "-f", key, "-n",
                            f"shachofen-release-{tag}", manifest], check=True)
            opts = dict(key=public, fingerprint=fingerprint, commit=commit, before_publication=True)
            verify(root, tag, **opts)
            for bad in ({"commit": "f" * 40}, {"fingerprint": "SHA256:wrong"}):
                with self.assertRaises(ValueError):
                    verify(root, tag, **(opts | bad))
            with self.assertRaisesRegex(ValueError, "missing signed"):
                verify(root, tag, key=public, fingerprint=fingerprint)
            manifest.write_bytes(b"changed")
            with self.assertRaises(subprocess.CalledProcessError):
                verify(root, tag, **opts)

    def test_candidate_sidecars(self):
        for sdk in (False, True):
            with tempfile.TemporaryDirectory() as work:
                root = Path(work)
                dist = root / "dist"
                dist.mkdir()
                target = "aarch64-apple-darwin"
                head = "a" * 40
                prefix = f"shachofen-sdk-draft-{head}-" if sdk else "shachofen-"
                checks = []
                for suffix in (".tar.gz", ".cdx.json", ".build.json"):
                    file = dist / (prefix + target + suffix)
                    file.write_bytes(b"fixture")
                    sidecar = dist / (file.name + ".sha256")
                    sidecar.write_text(f"{digest(file)}  {file.name}\n", newline="")
                    checks.append(sidecar)
                for sidecar in checks:
                    original = sidecar.read_bytes()
                    sidecar.unlink()
                    with self.assertRaisesRegex(ValueError, "three sidecars"):
                        verify_candidate(dist, root / "unpacked", target, head, sdk)
                    sidecar.write_bytes(b"0" * 64 + original[64:])
                    with self.assertRaisesRegex(ValueError, "invalid checksum"):
                        verify_candidate(dist, root / "unpacked", target, head, sdk)
                    sidecar.write_bytes(original)
                self.assertFalse((root / "unpacked").exists())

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
