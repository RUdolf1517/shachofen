"""Cross-decode synthetic archives between two trusted 0x87–0x8A CLI builds."""
import argparse
from itertools import product
import os
from pathlib import Path
import subprocess
import tempfile


def check(writer, reader, key):
    # Cross a 4096-byte record boundary even after compression.
    data = os.urandom(4113)
    credentials = ["--format", "v2", "--key-file", key]
    for aes, compressed, parity in product([False, True], repeat=3):
        flags = ["--chunk-size", "4096", "--ecc", str(int(parity))]
        if aes:
            flags.append("--aes")
        if compressed:
            flags.append("--compress")
        key.write_bytes(os.urandom(32))
        archive = subprocess.check_output(
            [writer, "encode", *credentials, *flags, "-", "-"], input=data)
        recovered = subprocess.check_output(
            [reader, "decode", *credentials, "-", "-"], input=archive)
        if recovered != data:
            raise ValueError(f"round trip failed for {writer} to {reader} with {flags}")
    print(f"{writer} to {reader} passed all eight combinations")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("previous", type=Path)
    parser.add_argument("candidate", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "key"
        check(args.previous.resolve(), args.candidate.resolve(), path)
        check(args.candidate.resolve(), args.previous.resolve(), path)
