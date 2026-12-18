"""Linux release measurements with synthetic input and disposable credentials."""
import argparse
import csv
import hashlib
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import time

PROFILES = {
    "v0": [],
    "0x87": ["--ecc", "0"],
    "0x88": [],
    "0x89": ["--ecc", "0", "--compress"],
    "0x8A": ["--compress"],
}


def run(args, scratch):
    start = time.monotonic()
    disk = 0
    missed = 0
    samples = 0
    with subprocess.Popen(args, env=dict(os.environ, TMPDIR=str(scratch))) as proc:
        while True:
            pid, status, usage = os.wait4(proc.pid, os.WNOHANG)
            if pid:
                proc.returncode = os.waitstatus_to_exitcode(status)
                if proc.returncode:
                    raise subprocess.CalledProcessError(proc.returncode, args)
                if missed:
                    print(f"Skipped {missed} unreadable /proc samples", file=sys.stderr)
                    if not samples:
                        raise PermissionError("No readable temporary storage samples")
                return round(time.monotonic() - start, 3), usage.ru_maxrss, disk
            files = {}
            try:
                for fd in Path(f"/proc/{proc.pid}/fd").iterdir():
                    if os.readlink(fd).startswith(str(scratch) + "/"):
                        st = fd.stat()
                        files[st.st_ino] = st.st_blocks * 512
            except (FileNotFoundError, ProcessLookupError):
                pass  # The child exited or closed a descriptor.
            except PermissionError:
                # Linux may revoke access as the child exits. Keep reaping via wait4.
                missed += 1
            else:
                samples += 1
                disk = max(disk, sum(files.values()))
            time.sleep(0.01)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").digest()


def measure(binary, size, kind, profiles, writer):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve()
        source, key, scratch = (root / name for name in ("input", "key", "scratch"))
        scratch.mkdir()
        key.write_bytes(os.urandom(32))
        rng = random.Random(1517)
        with source.open("wb") as stream:
            for start in range(0, size, 1 << 20):
                count = min(size - start, 1 << 20)
                stream.write(rng.randbytes(count) if kind == "random" else bytes(count))
        expected = digest(source)
        for profile in profiles:
            games, out = root / "games", root / "output"
            opts = [] if profile == "v0" else ["--format", "v2", "--key-file", key]
            enc = run([binary, "encode", "-q", *opts, *PROFILES[profile], source, games], scratch)
            dec = run([binary, "decode", "-q", *opts, games, out], scratch)
            if digest(out) != expected:
                raise ValueError(f"{profile} SHA-256 mismatch")
            with games.open("rb") as stream:
                count = sum(line.startswith(b"[Result ") for line in stream)
            writer.writerow([kind, size, profile, games.stat().st_size, count, *enc, *dec])
            sys.stdout.flush()
            games.unlink()
            out.unlink()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--bytes", type=int, nargs="+", default=[1024])
    parser.add_argument("--kind", choices=["random", "zeros"], default="random")
    parser.add_argument("--profiles", choices=PROFILES, nargs="+", default=list(PROFILES))
    args = parser.parse_args()
    if not sys.platform.startswith("linux") or not all(0 < n <= 1 << 30 for n in args.bytes):
        parser.error("Linux and 1 through 1073741824 bytes required")
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["input", "bytes", "profile", "pgn_bytes", "games",
                     "encode_s", "encode_rss_KiB", "encode_tmp_bytes",
                     "decode_s", "decode_rss_KiB", "decode_tmp_bytes"])
    for size in args.bytes:
        measure(args.binary.resolve(), size, args.kind, args.profiles, writer)
