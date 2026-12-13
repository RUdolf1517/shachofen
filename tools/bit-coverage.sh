#!/usr/bin/env bash
# Measure actual branch coverage of the public bit streams in isolation.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
host=$(rustc +nightly -vV | sed -n 's/^host: //p')
llvm="$(rustc +nightly --print sysroot)/lib/rustlib/$host/bin"
export RUSTFLAGS="-Cinstrument-coverage -Zcoverage-options=branch"
export LLVM_PROFILE_FILE="$work/build-%p-%m.profraw"
cargo +nightly test --locked -p shachofen-core --test bit_stream --no-run \
  --message-format=json > "$work/build.jsonl"
exe=$(python3 - "$work/build.jsonl" <<'PY'
import json
import sys

with open(sys.argv[1]) as log:
    binary, = (item["executable"] for item in map(json.loads, log)
               if item.get("executable") and item["target"]["name"] == "bit_stream")
print(binary)
PY
)
LLVM_PROFILE_FILE="$work/test.profraw" "$exe"
"$llvm/llvm-profdata" merge -sparse "$work/test.profraw" -o "$work/test.profdata"
args=("$exe" "-instr-profile=$work/test.profdata" crates/shachofen-core/src/bits.rs)
"$llvm/llvm-cov" report "${args[@]}"
"$llvm/llvm-cov" export -summary-only "${args[@]}" > "$work/summary.json"
python3 - "$work/summary.json" <<'PY'
import json
import sys

with open(sys.argv[1]) as report:
    stats = json.load(report)["data"][0]["totals"]["branches"]
if not stats["count"] or stats["covered"] != stats["count"]:
    sys.exit(f"Incomplete bits.rs branch coverage: {stats}")
PY
