#!/usr/bin/env bash
# Run from the repository root. Keep evidence separate from mutable corpora.
set -euo pipefail
target=${1:?expected target}
seconds=${2:-14400}
[[ $seconds =~ ^[1-9][0-9]{0,5}$ ]] || exit 2
case "$target" in
  decode|pgn|container|encrypted|carrier|ecc) ;;
  *) echo "Unknown fuzz target: $target" >&2; exit 2 ;;
esac
mkdir -p target/review
run=$(mktemp -d "target/review/$target.XXXXXXXX")
echo "Evidence: $run"
corpus="$run/corpus"
mkdir "$corpus"
case "$target" in
  decode|pgn) cp tests/fixtures/*.pgn tests/fixtures/pgn/*.pgn "$corpus/" ;;
  carrier) cp crates/shachofen-carrier/tests/vector.pgn "$corpus/" ;;
  container|encrypted)
    fixture=vectors
    if [[ $target == encrypted ]]; then fixture=encrypted; fi
    python3 - "$fixture" "$corpus" <<'PY'
from pathlib import Path
import sys

vectors = Path(f"crates/shachofen-v2/tests/{sys.argv[1]}.hex")
for index, line in enumerate(vectors.read_text().splitlines()):
    Path(sys.argv[2], str(index)).write_bytes(bytes.fromhex(line))
PY
    ;;
  ecc) printf '\000\000\000\000' > "$corpus/missing" ;;
esac
{
  git rev-parse HEAD
  git status --short --untracked-files=no
  sha256sum Cargo.lock fuzz/Cargo.lock > "$run/locks.sha256"
  cat "$run/locks.sha256"
  rustc +nightly -Vv
  cargo +nightly fuzz --version
  echo "target=$target seconds=$seconds"
  date -u
} > "$run/environment.txt"
cargo +nightly fuzz run "$target" "$corpus" -- \
  -max_total_time="$seconds" -print_final_stats=1 > "$run/run.log" 2>&1 ||
  { tail -40 "$run/run.log"; exit 1; }
tail -10 "$run/run.log"
grep -q '^stat::number_of_executed_units:' "$run/run.log"
sha256sum --check "$run/locks.sha256"
awk -v minimum="$seconds" '
  /^Done [0-9]+ runs in [0-9]+ second/ && $2 > 0 && $5 >= minimum { complete=1 }
  END { exit !complete }
' "$run/run.log"
