"""Write or verify the exact contents of a local SDK adapter bundle."""
import argparse
import hashlib
from pathlib import Path
import sys


def check(root, create=False):
    bridge = "shachofen-bridge.exe" if sys.platform == "win32" else "shachofen-bridge"
    names = {bridge, "shachofen_draft-2.0.0a0-py3-none-any.whl", "shachofen-draft-2.0.0-alfa.tgz"}
    files = list(root.iterdir())
    if ({p.name for p in files} != (names if create else names | {"SHA256SUMS"})
            or any(p.is_symlink() or not p.is_file() for p in files)):
        raise ValueError("unexpected adapter bundle contents")
    lines = []
    for name in sorted(names):
        with (root / name).open("rb") as stream:
            digest = hashlib.sha256()
            for chunk in iter(lambda: stream.read(1024 * 1024), b""):
                digest.update(chunk)
        lines.append(f"{digest.hexdigest()}  {name}\n")
    expected = "".join(lines).encode("ascii")
    manifest = root / "SHA256SUMS"
    if create:
        manifest.write_bytes(expected)
    elif manifest.read_bytes() != expected:
        raise ValueError("adapter checksum mismatch")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("directory", type=Path)
    parser.add_argument("--create", action="store_true")
    args = parser.parse_args()
    check(args.directory, args.create)
