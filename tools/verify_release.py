"""Verify a complete Shachofen release download before installing any files."""
import argparse
import hashlib
from pathlib import Path
import re
import subprocess
import tempfile


def verify_maintainer(tag, key, fingerprint, signature, raw, expected_commit):
    """Use one explicitly trusted SSH signing key for both signatures."""
    if not key or not fingerprint or not signature.is_file():
        raise ValueError("stable releases require a trusted key, fingerprint and SHA256SUMS.sig")
    parts = key.read_text().strip().split()
    if len(parts) < 2 or not re.fullmatch(r"[a-zA-Z0-9@._+-]+", parts[0]) or not re.fullmatch(
            r"[A-Za-z0-9+/]+=*", parts[1]):
        raise ValueError("expected one SSH public key")
    with tempfile.TemporaryDirectory() as work:
        public = Path(work) / "key.pub"
        public.write_text(f"{parts[0]} {parts[1]}\n")
        actual = subprocess.check_output(["ssh-keygen", "-lf", public, "-E", "sha256"],
                                         text=True).split()[1]
        if actual != fingerprint:
            raise ValueError("unexpected maintainer fingerprint")
        allowed = Path(work) / "allowed"
        allowed.write_text("release " + public.read_text())
        ref = f"refs/tags/{tag}"
        obj = subprocess.check_output(["git", "rev-parse", "--verify", ref], text=True).strip()
        header = subprocess.check_output(["git", "cat-file", "tag", obj])
        if (f"tag {tag}".encode() not in header.split(b"\n\n", 1)[0].splitlines()
                or b"\n-----BEGIN SSH SIGNATURE-----" not in header):
            raise ValueError("expected a matching SSH-signed tag")
        subprocess.run(["git", "-c", f"gpg.ssh.allowedSignersFile={allowed}",
                        "verify-tag", obj], check=True)
        commit = subprocess.check_output(["git", "rev-parse", obj + "^{commit}"], text=True).strip()
        if expected_commit and commit != expected_commit:
            raise ValueError("tag differs from reviewed commit")
        subprocess.run(["ssh-keygen", "-Y", "verify", "-f", allowed, "-I", "release",
                        "-n", f"shachofen-release-{tag}", "-s", signature.resolve()],
                       input=raw, check=True)


def verify(directory, tag, *, key=None, fingerprint=None, before_publication=False, commit=None):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.-]+)?", tag):
        raise ValueError("invalid release tag")
    ref = "refs/heads/main" if tag == "v2.0.0-alfa" else f"refs/tags/{tag}"
    identity = f"https://github.com/RUdolf1517/shachofen/.github/workflows/sign-release.yml@{ref}"
    manifest = directory / "SHA256SUMS"
    bundle = directory / "SHA256SUMS.sigstore.json"
    files = list(directory.iterdir())
    if any(p.is_symlink() or not p.is_file() for p in files):
        raise ValueError("release directory must contain regular files only")
    stable = "-" not in tag
    if before_publication and (not stable or not commit or bundle in files):
        raise ValueError("preflight requires a stable tag, reviewed commit and unpublished files")
    if manifest not in files or (not before_publication and bundle not in files):
        raise ValueError("missing signed release manifest")
    raw = manifest.read_bytes()
    if tag == "v2.0.0-alfa" and hashlib.sha256(raw).hexdigest() != (
        "8c55de8eed55b55e5978712f9d193e50e61d8e45099154f081fa0ba40b372e43"
    ):
        raise ValueError("unexpected legacy preview manifest")
    signature = directory / "SHA256SUMS.sig"
    if stable:
        verify_maintainer(tag, key, fingerprint, signature, raw, commit)
    if not before_publication:
        subprocess.run(["cosign", "verify-blob", "--bundle", bundle.resolve(),
                        "--certificate-identity", identity,
                        "--certificate-oidc-issuer", "https://token.actions.githubusercontent.com",
                        manifest.resolve()], check=True, timeout=120)
    if manifest.read_bytes() != raw:
        raise ValueError("manifest changed during verification")
    pending = {p.name for p in files} - {manifest.name, bundle.name}
    if stable:
        pending.remove(signature.name)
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
    parser.add_argument("--key", type=Path, help="trusted maintainer SSH public key")
    parser.add_argument("--fingerprint", help="independently trusted SHA256 fingerprint")
    parser.add_argument("--commit", help="full reviewed commit ID")
    parser.add_argument("--before-publication", action="store_true")
    args = parser.parse_args()
    verify(**vars(args))
    print("Stable preflight passed" if args.before_publication else "Release signatures and digests verified")
