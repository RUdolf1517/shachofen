#!/usr/bin/env bash
# Run in a clean checkout on a native runner with Rust, Python 3.12+ and Node 24.
set -euo pipefail
target=$(rustc -vV | sed -n 's/^host: //p')
exe=shachofen-bridge
if [[ $target == *windows* ]]; then exe+=.exe; fi
mkdir -p target
work=$(mktemp -d target/sdk-check.XXXXXXXX)
"${PYTHON:-python3}" tools/package_candidate.py "$target" --sdk --out "$work/dist" --repeat-out "$work/repeat"
cmp "$work"/{dist,repeat}/*.tar.gz
"${PYTHON:-python3}" -O tools/verify_candidate.py "$work/dist" "$work/clean" "$target" --sdk
(
  cd "$work/clean"
  "${PYTHON:-python3}" test_interop.py "$exe"
  "${PYTHON:-python3}" test_desktop.py "$exe"
  node test_desktop.mjs "$exe"
)
echo "Draft archives in $work/dist"
