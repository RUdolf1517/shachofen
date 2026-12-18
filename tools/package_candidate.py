"""Bundle an existing default-feature CLI with a Cargo component inventory."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import tomllib


def inventory(target, root="shachofen-cli"):
    packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
    lines = subprocess.check_output([
        "cargo", "tree", "--locked", "--target", target, "-p", root,
        "--edges", "normal,build", "--prefix", "none", "--format", "{p}",
    ], text=True).splitlines()
    components = []
    for name, version in sorted({tuple(line.split()[:2]) for line in lines}):
        version = version.removeprefix("v")
        package, = [p for p in packages if p["name"] == name and p["version"] == version]
        item = {"type": "library", "name": name, "version": version}
        if name == root:
            item["type"] = "application"
        if "checksum" in package:
            item["hashes"] = [{"alg": "SHA-256", "content": package["checksum"]}]
        components.append(item)
    return {"bomFormat": "CycloneDX", "specVersion": "1.5", "version": 1,
            "components": components}


def check_architecture(binary, target):
    """Check thin native binaries before labelling CLI and SDK archives."""
    arch = target.split("-", 1)[0]
    with binary.open("rb") as stream:
        header = stream.read(64)
        if len(header) != 64:
            raise ValueError("Truncated executable")
        if target.endswith("-apple-darwin"):
            # Little-endian MH_MAGIC_64 followed by cputype.
            machines = {0x01000007: "x86_64", 0x0100000C: "aarch64"}
            actual = (machines.get(int.from_bytes(header[4:8], "little"))
                      if header.startswith(b"\xcf\xfa\xed\xfe") else None)
        elif "-linux-" in target:
            machines = {62: "x86_64", 183: "aarch64"}
            actual = (machines.get(int.from_bytes(header[18:20], "little"))
                      if header.startswith(b"\x7fELF\x02\x01") else None)
        elif "-windows-" in target:
            stream.seek(int.from_bytes(header[60:64], "little"))
            pe = stream.read(6)
            machines = {0x8664: "x86_64", 0xAA64: "aarch64"}
            actual = (machines.get(int.from_bytes(pe[4:], "little"))
                      if header.startswith(b"MZ") and pe.startswith(b"PE\0\0") else None)
        else:
            raise ValueError(f"Unsupported candidate target: {target}")
    if actual != arch:
        raise ValueError(f"{binary} does not match {target} (detected {actual})")


def package(binary, target, out, sdk=False):
    check_architecture(binary, target)
    base = f"shachofen-{target}"
    files = [binary, Path("README.md"), Path("LICENSE")]
    root = "shachofen-cli"
    if sdk:
        if binary.name not in ("shachofen-bridge", "shachofen-bridge.exe"):
            raise ValueError("expected the draft SDK bridge")
        revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
        base = f"shachofen-sdk-draft-{revision}-{target}"
        root = "shachofen-v2"
        files = [binary, Path("LICENSE"), Path("docs/sdk.md")]
        files.extend(Path("sdk", name) for name in (
            "desktop.py", "desktop.mjs", "shachofen.py", "shachofen.mjs",
            "package.json", "pyproject.toml", "setup.cfg", "__init__.py",
            "test_desktop.py", "test_desktop.mjs", "test_interop.py", "test_native_store.py",
        ))
    out.mkdir(parents=True, exist_ok=True)
    sbom = out / f"{base}.cdx.json"
    sbom.write_bytes((json.dumps(inventory(target, root), indent=2) + "\n").encode())
    archive = out / f"{base}.tar.gz"
    with archive.open("wb") as stream, gzip.GzipFile(
        filename="", mode="wb", fileobj=stream, mtime=0
    ) as compressed, tarfile.open(fileobj=compressed, mode="w") as tar:
        for path in [*files, sbom]:
            entry = tarfile.TarInfo(path.name)
            entry.mode = 0o755 if path == binary else 0o644
            entry.size = path.stat().st_size
            with path.open("rb") as src:
                tar.addfile(entry, src)
    for path in (archive, sbom):
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        Path(f"{path}.sha256").write_bytes(f"{digest}  {path.name}\n".encode())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("target")
    parser.add_argument("--out", type=Path, default=Path("dist"))
    parser.add_argument("--sdk", action="store_true")
    args = parser.parse_args()
    package(args.binary, args.target, args.out, args.sdk)
