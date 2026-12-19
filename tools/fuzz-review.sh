#!/usr/bin/env bash
# Run from the repository root. Keep evidence separate from mutable corpora.
set -euo pipefail
mode=explore
if [[ ${1:-} == --evidence ]]; then mode=evidence; shift; fi
target=${1:?expected target}
seconds=${2:-14400}
[[ $seconds =~ ^[1-9][0-9]{0,5}$ ]] || exit 2
case "$target" in
  decode|pgn|container|encrypted|carrier|ecc) ;;
  *) echo "Unknown fuzz target: $target" >&2; exit 2 ;;
esac
check_source() {
  local state current
  current=$(git rev-parse HEAD)
  state=$(git status --porcelain=v1 --untracked-files=all --ignore-submodules=none)
  if [[ -n $state || $current != "$revision" ]]; then
    echo "Evidence requires unchanged HEAD and a clean source tree" >&2
    exit 1
  fi
}
revision=$(git rev-parse HEAD)
if [[ $mode == evidence ]]; then check_source; fi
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
  echo "revision=$revision mode=$mode"
  if [[ $mode == evidence ]]; then
    for lock in Cargo.lock fuzz/Cargo.lock; do
      git show "$revision:$lock" | cmp -s - "$lock"
    done
  fi
  sha256sum Cargo.lock fuzz/Cargo.lock > "$run/locks.sha256"
  cat "$run/locks.sha256"
  seed=$(cd "$corpus" && sha256sum -- * | LC_ALL=C sort | sha256sum)
  echo "initial_corpus_sha256=${seed%% *}"
  rustc +nightly -Vv
  cargo +nightly -V
  cargo +nightly fuzz --version
  echo "target=$target seconds=$seconds"
  date -u
} > "$run/environment.txt"
cargo +nightly fuzz run "$target" "$corpus" -- \
  -max_total_time="$seconds" -print_final_stats=1 > "$run/run.log" 2>&1 ||
  { echo "Validation failed. Inspect the private run log locally." >&2; exit 1; }
grep -Eq '^stat::number_of_executed_units:[[:space:]]+[1-9][0-9]*[[:space:]]*$' "$run/run.log"
sha256sum --check "$run/locks.sha256"
if [[ $mode == evidence ]]; then check_source; fi
duration=$(awk -v minimum="$seconds" '
  /^Done [0-9]+ runs in [0-9]+ second/ && $2 > 0 && $5 >= minimum { print $2, $5; complete=1 }
  END { exit !complete }
' "$run/run.log")
if [[ $mode == evidence ]]; then
  printf '%s\n' "$duration" > "$run/duration.txt"
  if [[ -n ${GITHUB_OUTPUT:-} ]]; then echo "directory=$run" >> "$GITHUB_OUTPUT"; fi
else
  echo "Exploratory run only. No release credit."
fi
