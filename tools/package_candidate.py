"""Bundle an existing default-feature CLI with a Cargo component inventory."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import subprocess
import tarfile
import tomllib


def inventory(target):
    packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
    lines = subprocess.check_output([
        "cargo", "tree", "--locked", "--target", target, "-p", "shachofen-cli",
        "--edges", "normal,build", "--prefix", "none", "--format", "{p}",
    ], text=True).splitlines()
    components = []
    for name, version in sorted({tuple(line.split()[:2]) for line in lines}):
        version = version.removeprefix("v")
        package, = [p for p in packages if p["name"] == name and p["version"] == version]
        item = {"type": "library", "name": name, "version": version}
        if name == "shachofen-cli":
            item["type"] = "application"
        if "checksum" in package:
            item["hashes"] = [{"alg": "SHA-256", "content": package["checksum"]}]
        components.append(item)
    return {"bomFormat": "CycloneDX", "specVersion": "1.5", "version": 1,
            "components": components}


def package(binary, target, out):
    out.mkdir(parents=True, exist_ok=True)
    sbom = out / f"shachofen-{target}.cdx.json"
    sbom.write_bytes((json.dumps(inventory(target), indent=2) + "\n").encode())
    archive = out / f"shachofen-{target}.tar.gz"
    with archive.open("wb") as stream, gzip.GzipFile(
        filename="", mode="wb", fileobj=stream, mtime=0
    ) as compressed, tarfile.open(fileobj=compressed, mode="w") as tar:
        for path in (binary, Path("README.md"), Path("LICENSE"), sbom):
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
    args = parser.parse_args()
    package(args.binary, args.target, args.out)
