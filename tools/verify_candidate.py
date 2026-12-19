"""Check the exact native candidate file set, then unpack into a new directory."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def verify(dist, destination, target, revision, sdk=False):
    base = f"shachofen-sdk-draft-{revision}-{target}" if sdk else f"shachofen-{target}"
    archive, inventory, metadata = [dist / (base + suffix)
                                    for suffix in (".tar.gz", ".cdx.json", ".build.json")]
    artifacts = {archive, inventory, metadata}
    expected = artifacts | {p.with_name(p.name + ".sha256") for p in artifacts}
    actual = set(dist.iterdir())
    if actual != expected or any(p.is_symlink() or not p.is_file() for p in actual):
        raise ValueError("expected exactly the archive, inventory, build record and three sidecars")
    for path in artifacts:
        sidecar = path.with_name(path.name + ".sha256")
        if sidecar.read_bytes() != f"{digest(path)}  {path.name}\n".encode("ascii"):
            raise ValueError(f"invalid checksum sidecar for {path.name}")

    record = json.loads(metadata.read_bytes())
    binary = ("shachofen-bridge" if sdk else "shachofen") + (".exe" if "-windows-" in target else "")
    required = {"target": target, "revision": revision, "binary": binary, "features": [],
                "package": "shachofen-v2" if sdk else "shachofen-cli",
                "sbom_sha256": digest(inventory)}
    if any(record.get(k) != v for k, v in required.items()):
        raise ValueError("unexpected build identity or inventory hash")
    bom = json.loads(inventory.read_bytes())
    names = {c["name"] for c in bom["components"]}
    needed = {"shachofen-v2", "hkdf", "chacha20poly1305"} if sdk else {"shachofen-core", "shachofen-cli"}
    excluded = "shachofen-cli" if sdk else "shachofen-v2"
    if bom.get("bomFormat") != "CycloneDX" or not needed <= names or excluded in names:
        raise ValueError("unexpected component inventory")

    destination.mkdir()
    with tarfile.open(archive, "r:gz") as tar:
        seen = set()
        for member in tar.getmembers():
            if (not member.isfile() or Path(member.name).name != member.name
                    or "\\" in member.name or member.name.casefold() in seen):
                raise ValueError("unexpected or duplicate archive member")
            seen.add(member.name.casefold())
        tar.extractall(destination, filter="data")
    for path in (inventory, metadata):
        if (destination / path.name).read_bytes() != path.read_bytes():
            raise ValueError(f"embedded {path.name} differs from sidecar payload")
    if digest(destination / binary) != record["sha256"]:
        raise ValueError("executable differs from build record")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("dist", type=Path)
    parser.add_argument("destination", type=Path)
    parser.add_argument("target")
    parser.add_argument("--sdk", action="store_true")
    args = parser.parse_args()
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    verify(args.dist, args.destination, args.target, head, args.sdk)
