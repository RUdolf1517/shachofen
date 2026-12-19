"""Verify a complete Shachofen release download before installing any files."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess


def verify(directory, tag):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.-]+)?", tag):
        raise ValueError("invalid release tag")
    ref = "refs/heads/main" if tag == "v2.0.0-alfa" else f"refs/tags/{tag}"
    identity = f"https://github.com/RUdolf1517/shachofen/.github/workflows/sign-release.yml@{ref}"
    manifest = directory / "SHA256SUMS"
    bundle = directory / "SHA256SUMS.sigstore.json"
    files = list(directory.iterdir())
    if any(p.is_symlink() or not p.is_file() for p in files):
        raise ValueError("release directory must contain regular files only")
    if manifest not in files or bundle not in files:
        raise ValueError("missing signed release manifest")
    raw = manifest.read_bytes()
    if tag == "v2.0.0-alfa" and hashlib.sha256(raw).hexdigest() != (
        "8c55de8eed55b55e5978712f9d193e50e61d8e45099154f081fa0ba40b372e43"
    ):
        raise ValueError("unexpected legacy preview manifest")
    subprocess.run(["cosign", "verify-blob", "--bundle", bundle.resolve(),
                    "--certificate-identity", identity,
                    "--certificate-oidc-issuer", "https://token.actions.githubusercontent.com",
                    manifest.resolve()], check=True, timeout=120)
    if manifest.read_bytes() != raw:
        raise ValueError("manifest changed during verification")
    pending = {p.name for p in files} - {manifest.name, bundle.name}
    if not pending:
        raise ValueError("empty release")
    for line in raw.decode("ascii").splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  ([A-Za-z0-9][A-Za-z0-9_.+-]*)", line)
        if not match or match[2] not in pending:
            raise ValueError("invalid, missing or duplicate release asset")
        pending.remove(match[2])
        with (directory / match[2]).open("rb") as stream:
            if hashlib.file_digest(stream, "sha256").hexdigest() != match[1]:
                raise ValueError("asset digest mismatch")
    if pending:
        raise ValueError("extra unsigned release files")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("tag")
    args = parser.parse_args()
    verify(args.directory, args.tag)
    print("Release signature and all asset digests verified")
