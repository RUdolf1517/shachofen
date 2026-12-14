#!/usr/bin/env bash
# Run in a clean checkout on a native runner with Rust, Python 3.11+ and Node 24.
set -euo pipefail
target=$(rustc -vV | sed -n 's/^host: //p')
exe=shachofen-bridge
if [[ $target == *windows* ]]; then exe+=.exe; fi
cargo build --locked --release -p shachofen-v2 --example shachofen-bridge
mkdir -p target
work=$(mktemp -d target/sdk-check.XXXXXXXX)
for dir in dist repeat; do
  "${PYTHON:-python3}" tools/package_candidate.py "target/release/examples/$exe" "$target" --sdk --out "$work/$dir"
done
cmp "$work"/{dist,repeat}/*.tar.gz
mkdir "$work/clean"
(
  cd "$work/clean"
  tar -xzf ../dist/*.tar.gz
  "${PYTHON:-python3}" - <<'PY'
import hashlib, json, pathlib
for file in pathlib.Path("../dist").glob("*.sha256"):
    digest, name = file.read_text().split()
    assert hashlib.sha256((file.parent / name).read_bytes()).hexdigest() == digest
bom, = pathlib.Path(".").glob("*.cdx.json")
assert bom.read_bytes() == (file.parent / bom.name).read_bytes()
names = {c["name"] for c in json.loads(bom.read_bytes())["components"]}
assert {"shachofen-v2", "hkdf", "chacha20poly1305"} <= names
assert "shachofen-cli" not in names
PY
  "${PYTHON:-python3}" test_interop.py "$exe"
  "${PYTHON:-python3}" test_desktop.py "$exe"
  node test_desktop.mjs "$exe"
)
echo "Draft archives in $work/dist"
