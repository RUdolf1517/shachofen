"""Measure standalone payload throughput and verify recovered bytes on Linux."""
import argparse
import measurement_report
import hashlib
import random
import resource
import subprocess
import tempfile
import time
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("binary", type=measurement_report.executable)
parser.add_argument("--mib", type=int, default=1)
measurement_report.options(parser, "throughput.json")
args = parser.parse_args()
if args.mib <= 0 or (args.reference and args.mib != 100):
    parser.error("positive MiB required, use 100 MiB for reference assessment")


def measure(command, src, dst):
    start = time.perf_counter()
    subprocess.run([args.binary, command, "-q", src, dst], check=True)
    elapsed = time.perf_counter() - start
    rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    rate = args.mib * 1024 / elapsed
    print(command, round(rate, 2), "KiB/s",
          rss, "KiB cumulative child peak RSS", flush=True)
    return rate


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").digest()


with tempfile.TemporaryDirectory() as tmp:
    source, games, recovered = (Path(tmp) / s for s in ("input", "games", "output"))
    rng = random.Random(1517)
    with source.open("wb") as stream:
        for _ in range(args.mib):
            stream.write(rng.randbytes(1 << 20))
    enc = measure("encode", source, games)
    dec = measure("decode", games, recovered)
    if digest(source) != digest(recovered):
        raise ValueError("SHA-256 mismatch")
    print("SHA-256 OK")

measurement_report.save(args, "throughput", {"payload_mib": args.mib,
                         "encode_kib_s": enc, "decode_kib_s": dec},
                        enc >= 150 and dec >= 2048)
