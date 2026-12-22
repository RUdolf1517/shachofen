#!/usr/bin/env bash
# GNU/Linux. Measure a single synthetic round trip without storing the PGN.
set -euo pipefail
binary=${1:?expected binary}
profile=${2:?expected profile}
kind=${3:?expected random or zeros}
bytes=${4:-1073741824}
[[ $bytes =~ ^[1-9][0-9]{0,9}$ && $bytes -le 1073741824 ]] || exit 2
python3 "$(dirname "$0")/measure_profiles.py" "$binary" --profiles "$profile" --probe-only
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export TMPDIR="$work"
case "$kind" in
  zeros) truncate -s "$bytes" "$work/input" ;;
  random) head -c "$bytes" /dev/urandom > "$work/input" ;;
  *) exit 2 ;;
esac
common=()
extra=()
case "$profile" in
  v0) ;;
  0x87) extra=(--ecc 0) ;;
  0x88) ;;
  0x89) extra=(--compress --ecc 0) ;;
  0x8A) extra=(--compress) ;;
  *) exit 2 ;;
esac
if [[ $profile != v0 ]]; then
  head -c 32 /dev/urandom > "$work/key"
  common=(--format v2 --key-file "$work/key")
fi
start=$(date +%s%N)
"$binary" encode -q "${common[@]}" "${extra[@]}" "$work/input" - |
  python3 -c '
import sys
n = 0
while block := sys.stdin.buffer.read(1 << 20):
    n += len(block)
    sys.stdout.buffer.write(block)
print(n, file=open(sys.argv[1], "w"))
' "$work/length" |
  "$binary" decode -q "${common[@]}" - - |
  cmp "$work/input" -
printf '%s,%s,%s,%s,%s\n' "$profile" "$kind" "$bytes" "$(cat "$work/length")" "$(( $(date +%s%N) - start ))"
