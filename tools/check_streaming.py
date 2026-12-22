"""Linux v0 streaming evidence. Never materialize the PGN or recovered file."""
import argparse
from contextlib import ExitStack
import os
from pathlib import Path
import subprocess
import tempfile
import time

import measurement_report


def reap(child):
    _, status, usage = os.wait4(child.pid, 0)
    child.returncode = os.waitstatus_to_exitcode(status)
    if child.returncode:
        raise subprocess.CalledProcessError(child.returncode, child.args)
    return usage.ru_maxrss


def check(binary, source):
    start = time.monotonic_ns()
    with ExitStack() as stack:
        def spawn(*args, **kwargs):
            proc = stack.enter_context(subprocess.Popen(args, **kwargs))
            # Terminate remaining pipeline stages on setup or comparison errors.
            stack.callback(proc.kill)
            return proc

        enc = spawn(binary, "encode", "-q", source, "-", stdout=subprocess.PIPE)
        dec = spawn(binary, "decode", "-q", "-", "-", stdin=enc.stdout, stdout=subprocess.PIPE)
        enc.stdout.close()
        compare = spawn("cmp", "--", source, "-", stdin=dec.stdout)
        dec.stdout.close()
        reap(compare)
        decoder = reap(dec)
        encoder = reap(enc)
    return {"input_bytes": source.stat().st_size, "elapsed_ns": time.monotonic_ns() - start,
            "encode_rss_kib": encoder, "decode_rss_kib": decoder, "byte_equal": True}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=measurement_report.executable)
    parser.add_argument("--mib", type=int, default=1024)
    parser.add_argument("--corpus", action="store_true")
    measurement_report.options(parser, "streaming.json")
    args = parser.parse_args()
    if not 1 <= args.mib <= 1024 or (args.reference and args.mib != 1024):
        parser.error("use 1–1024 MiB, exactly 1024 for a reference assessment")
    results = {}
    if args.corpus:
        files = sorted((Path(__file__).resolve().parents[1] / "legacy/test").iterdir())
        if not files:
            raise SystemExit("empty legacy corpus")
        for path in files:
            results[path.name] = check(args.binary, path)
            print(path.name, results[path.name], flush=True)
    with tempfile.TemporaryDirectory() as work:
        source = Path(work) / "zeros"
        with source.open("wb") as stream:
            stream.truncate(args.mib << 20)
        sample = results["zeros"] = check(args.binary, source)
        print("zeros", sample)
    within = max(sample["encode_rss_kib"], sample["decode_rss_kib"]) < 32768
    measurement_report.save(args, "streaming", results, within)
    if args.mib == 1024 and not within:
        raise SystemExit("1 GiB streaming RSS exceeded the v1 limit")
