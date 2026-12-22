"""Linux release measurements with synthetic input and disposable credentials."""
import argparse
import measurement_report
from concurrent.futures import ThreadPoolExecutor
import csv
import hashlib
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile
from threading import Event
import time

PROFILES = {
    "v0": [],
    "0x87": ["--ecc", "0"],
    "0x88": [],
    "0x89": ["--ecc", "0", "--compress"],
    "0x8A": ["--compress"],
}


def preflight(binary, profile):
    """Probe the writer outside the timed interval with a small synthetic payload."""
    with tempfile.TemporaryDirectory() as work:
        key = Path(work) / "key"
        key.write_bytes(os.urandom(32))
        opts = [] if profile == "v0" else ["--format", "v2", "--key-file", key]
        data = b"demo"
        archive = subprocess.check_output(
            [binary, "encode", "-q", *opts, *PROFILES[profile], "-", "-"],
            input=data, timeout=60)
        report = subprocess.check_output(
            [binary, "inspect", *opts, "-"], input=archive, timeout=60).decode("ascii").splitlines()
        if profile == "v0":
            expected = {"payload_bytes": "4", "games": "1"}
        else:
            expected = {"draft": profile.lower(), "cipher": "1", "chunk_size": "65536",
                        "parity": "0" if profile in ("0x87", "0x89") else "2",
                        "compression": "zstd" if profile in ("0x89", "0x8A") else "none"}
            if not report or report[-1] != "authenticated=data repaired=[]":
                raise ValueError("unverified profile probe")
        fields = dict(token.split("=", 1) for token in report[0].split()) if report else {}
        if any(fields.get(k) != v for k, v in expected.items()):
            raise ValueError(f"unexpected benchmark profile for {profile}")


def scratch_sample(directory, scratch):
    files = {}
    incomplete = False
    try:
        for fd in directory.iterdir():
            try:
                if os.readlink(fd).startswith(str(scratch) + "/"):
                    st = fd.stat()
                    files[st.st_dev, st.st_ino] = st.st_blocks * 512
            except (FileNotFoundError, ProcessLookupError):
                incomplete = True
    except (FileNotFoundError, ProcessLookupError):
        incomplete = True
    if incomplete and not files:
        return None
    return sum(files.values())


def sample_peak(pid, scratch, stopped, interval):
    directory = Path(f"/proc/{pid}/fd")
    disk = None
    denied = 0
    while not stopped.is_set():
        try:
            sample = scratch_sample(directory, scratch)
        except PermissionError:
            # procfs can revoke access during exit before wait4 returns.
            if stopped.wait(0.001):
                break
            denied += 1
        else:
            if sample is not None:
                disk = max(disk or 0, sample)
        if stopped.wait(interval):
            break
    if denied:
        print(f"Skipped {denied} unreadable /proc samples", file=sys.stderr)
        if disk is None:
            raise PermissionError("No readable temporary storage samples")
    return disk


def run(args, scratch, *, interval=0.01):
    stopped = Event()
    with ThreadPoolExecutor(max_workers=1) as pool:
        start = time.monotonic_ns()
        with subprocess.Popen(args, env=dict(os.environ, TMPDIR=str(scratch))) as proc:
            peak = pool.submit(sample_peak, proc.pid, scratch, stopped, interval)
            try:
                _, status, usage = os.wait4(proc.pid, 0)
                elapsed = time.monotonic_ns() - start
                proc.returncode = os.waitstatus_to_exitcode(status)
            finally:
                stopped.set()
            if proc.returncode:
                raise subprocess.CalledProcessError(proc.returncode, args)
            return elapsed / 1e9, usage.ru_maxrss, peak.result()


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
    parser.add_argument("binary", type=measurement_report.executable)
    parser.add_argument("--bytes", type=int, nargs="+", default=[1024])
    parser.add_argument("--kind", choices=["random", "zeros"], default="random")
    parser.add_argument("--profiles", choices=PROFILES, nargs="+", default=list(PROFILES))
    parser.add_argument("--probe-only", action="store_true")
    args = parser.parse_args()
    if not sys.platform.startswith("linux") or not all(0 < n <= 1 << 30 for n in args.bytes):
        parser.error("Linux and 1 through 1073741824 bytes required")
    for profile in args.profiles:
        preflight(args.binary, profile)
    if args.probe_only:
        sys.exit(0)
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["input", "bytes", "profile", "pgn_bytes", "games",
                     "encode_s", "encode_rss_KiB", "encode_tmp_bytes",
                     "decode_s", "decode_rss_KiB", "decode_tmp_bytes"])
    for size in args.bytes:
        measure(args.binary, size, args.kind, args.profiles, writer)
