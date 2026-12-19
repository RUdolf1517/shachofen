"""Build and package a native CLI or draft bridge from a clean checkout."""
import argparse
import configparser
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import tomllib
import tempfile
import os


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


def check_linkage(binary, target):
    if target.endswith("-linux-musl"):
        # Static PIE can have a dynamic section, but no interpreter or shared dependencies.
        elf = subprocess.check_output(["readelf", "-W", "-l", "-d", binary],
                                      env=dict(os.environ, LC_ALL="C"), text=True)
        if "INTERP" in elf or "(NEEDED)" in elf or "LOAD" not in elf:
            raise ValueError("musl candidate must be statically linked")


def revision():
    if subprocess.check_output(["git", "status", "--porcelain", "--untracked-files=all"]):
        raise ValueError("package from a clean checkout with output outside source paths")
    return subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def verify_binary(binary, record):
    check_architecture(binary, record["target"])
    check_linkage(binary, record["target"])
    if binary.name != record["binary"] or digest(binary) != record["sha256"]:
        raise ValueError("candidate digest or filename mismatch")
    if record["package"] == "shachofen-cli":
        actual = subprocess.check_output([binary.resolve(), "--version"], text=True,
                                         timeout=15).strip()
        if actual != record["cli_version"]:
            raise ValueError("CLI version, revision or enabled formats differ from the build")


def build(target, sdk, directory):
    head = revision()
    root = "shachofen-v2" if sdk else "shachofen-cli"
    kind, name = ("example", "shachofen-bridge") if sdk else ("bin", "shachofen")
    command = ["cargo", "build", "--release", "--locked", "--target", target,
               "--target-dir", directory, "-p", root, "--" + kind, name,
               "--message-format=json-render-diagnostics"]
    events = subprocess.check_output(command, text=True).splitlines()
    artifact, = [e for e in map(json.loads, events) if e["reason"] == "compiler-artifact"
                 and e["target"]["name"] == name and kind in e["target"]["kind"]
                 and e["executable"]]
    binary = Path(artifact["executable"])
    if artifact["features"] or not binary.resolve().is_relative_to(Path(directory).resolve()):
        raise ValueError("unexpected features or Cargo executable location")
    if revision() != head:
        raise ValueError("source changed during build")
    version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    record = {"package": root, "version": version, "binary": binary.name,
              "revision": head, "target": target, "features": artifact["features"],
              "sha256": digest(binary), "cargo_lock_sha256": digest(Path("Cargo.lock")),
              "rustc": subprocess.check_output(["rustc", "-V"], text=True).strip()}
    if sdk:
        python = configparser.ConfigParser()
        python.read("sdk/setup.cfg")
        npm = json.loads(Path("sdk/package.json").read_text())
        rust = tomllib.loads(Path("crates/shachofen-v2/Cargo.toml").read_text())["package"]
        if (rust["version"] != version or npm["version"] != version or not npm["private"]
                or python["metadata"]["version"] != version.replace("-alfa", "a0")):
            raise ValueError("draft SDK versions or publication policy differ")
        record["adapters"] = {"python": python["metadata"]["version"], "node": npm["version"]}
    else:
        short = subprocess.check_output(["git", "rev-parse", "--short", head], text=True).strip()
        record["cli_version"] = f"shachofen {version} format v0 {short}"
    verify_binary(binary, record)
    return binary, record


def package(binary, record, out):
    target = record["target"]
    sdk = record["package"] == "shachofen-v2"
    base = f"shachofen-{target}"
    files = [binary, Path("README.md"), Path("LICENSE")]
    root = "shachofen-cli"
    if sdk:
        if binary.name not in ("shachofen-bridge", "shachofen-bridge.exe"):
            raise ValueError("expected the draft SDK bridge")
        revision = record["revision"]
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
    metadata = out / f"{base}.build.json"
    metadata.write_bytes((json.dumps(dict(record, sbom_sha256=digest(sbom)), indent=2) + "\n").encode())
    archive = out / f"{base}.tar.gz"
    with archive.open("wb") as stream, gzip.GzipFile(
        filename="", mode="wb", fileobj=stream, mtime=0
    ) as compressed, tarfile.open(fileobj=compressed, mode="w") as tar:
        for path in [*files, sbom, metadata]:
            entry = tarfile.TarInfo(path.name)
            entry.mode = 0o755 if path == binary else 0o644
            entry.size = path.stat().st_size
            with path.open("rb") as src:
                tar.addfile(entry, src)
    # Check the bytes actually shipped against the Cargo record kept in memory.
    with tempfile.TemporaryDirectory() as tmp:
        extracted = Path(tmp)
        with tarfile.open(archive, "r:gz") as tar:
            tar.extractall(extracted, filter="data")
        if ((extracted / metadata.name).read_bytes() != metadata.read_bytes()
                or (extracted / sbom.name).read_bytes() != sbom.read_bytes()):
            raise ValueError("packaged inventory or build record mismatch")
        verify_binary(extracted / binary.name, record)
    for path in (archive, sbom, metadata):
        Path(f"{path}.sha256").write_bytes(f"{digest(path)}  {path.name}\n".encode())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repeat-out", type=Path)
    parser.add_argument("target")
    parser.add_argument("--out", type=Path, default=Path("dist"))
    parser.add_argument("--sdk", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        binary, record = build(args.target, args.sdk, directory)
        for out in [args.out, args.repeat_out]:
            if out is not None:
                package(binary, record, out)
