# Shachofen user guide

## Install from a checkout

Run from the repository root with rustup and a native linker. The workspace
pins Rust 1.88.0. Linux needs a C toolchain, macOS needs Command Line Tools,
and Windows needs MSVC Build Tools and a Windows SDK. The experimental
feature builds Zstd with a C compiler. Use a shell with Cargo on PATH.

```sh
cargo install --locked --path crates/shachofen-cli
shachofen --version
shachofen --help
```

For a local experimental binary, keep a separate target directory so the
regular build cannot replace it.

```sh
cargo build --locked --release --target-dir target/draft -p shachofen-cli --features v2-draft
```

Run `target/draft/release/shachofen` on Linux or macOS and
`.\target\draft\release\shachofen.exe` in Windows PowerShell.
Check for “experimental v2” in its version. The examples below use Bash.
On Windows use binary files and compare with `Get-FileHash`. Avoid piping
raw bytes through text-oriented shells.

## First round trip

Use an empty working directory or new output names. This example creates
a private scratch directory and leaves it for inspection.

```bash
set -euo pipefail
umask 077
work=$(mktemp -d)
printf 'synthetic example' > "$work/source"
shachofen encode "$work/source" "$work/plain.pgn"
shachofen inspect "$work/plain.pgn"
shachofen decode "$work/plain.pgn" "$work/out"
cmp "$work/source" "$work/out"
```

Anyone can read v0. Keep a trusted checksum separately. Use `--strict-v0`
only for Python-compatible handling of arbitrary legal games. Decode accepts
mainline SAN from the standard start position with a result marker.
A dash selects stdin or stdout. Use `--stats` for a summary on stderr,
`--quiet` to suppress progress and statistics and `--force` only for intentional replacement.
File destinations are staged. Discard stdout on any failure.

## Encrypted experiment

Continue in the same shell from the checkout. Use synthetic data only.

```bash
bin=target/draft/release/shachofen
head -c 32 /dev/urandom > "$work/key"
"$bin" encode --format v2 --key-file "$work/key" --chunk-size 4096 --ecc 1 "$work/source" "$work/archive.pgn"
"$bin" inspect --format v2 "$work/archive.pgn"
"$bin" inspect --format v2 --key-file "$work/key" "$work/archive.pgn"
"$bin" decode --format auto --key-file "$work/key" "$work/archive.pgn" "$work/recovered"
cmp "$work/source" "$work/recovered"
```

Without credentials, `authenticated=unchecked` means that even a valid CRC
provides no proof of authenticity. For keyed inspection require both a
successful exit and `authenticated=data`. Read `repaired=[...]` as zero-based
data record indices. A missing parity record alone can be harmless.

For password testing omit the key option on encode and decode from a TTY,
or supply the same `--passphrase-file` on both calls. To authenticate with
inspect, supply a credential file explicitly. See [key handling](key-management.md).

| Encode setting | Effect |
|---|---|
| Default | ChaCha20-Poly1305, 65,536-byte chunks, two parity records per group of eight |
| `--aes` | Select AES-256-GCM |
| `--chunk-size N` | 4,096 to 1,048,576 bytes. Smaller chunks reduce the minimum parity cost |
| `--ecc N` | 0 disables repair. 1–8 add N parity records per group, including partial groups |
| `--compress` | Compress before encryption. Stored length remains visible. Avoid mixing secrets and externally supplied text |

Read commands infer these settings. Keep the PGN byte-for-byte, including
LF endings and tags. Decode attempts repair automatically. Work on a copy
and retain the original. Recovery needs an intact global header and usable
routing. If repair fails, retrieve an intact copy. See [bounds and temporary
storage](v2-review.md#bounds-and-residual-risk).

## Compatibility and migration

| Input | Reader and action |
|---|---|
| v0 | Default CLI, draft CLI in v0 mode, or frozen Python reference |
| 0x82 | Plaintext container experiment, library only |
| 0x83–0x86 | Retired. Use the matching old development build in isolation |
| 0x87 / 0x88 | Current draft without / with parity |
| 0x89 / 0x8A | Current compressed draft without / with parity |
| Stable format 2 | Reserved. No stable reader exists |

`--format auto` accepts marked draft v2 on decode and inspect only. It
never retries as v0. The v0 reader cannot reliably recognize stripped markers.
The PGN marker alone cannot identify the binary draft revision. Keep the
encoder revision and credentials separately from the archive.

For migration, save a copy of the old PGN, identify the producing build,
decode with that build and the original credential into private scratch
storage, then compare against a trusted digest. Encode into a new pathname
with the new build and a fresh credential. Decode again and compare bytes
before retiring any copies. A failed check ends the migration. Never change
version bytes or PGN tags by hand. No in-place upgrade is supported.

## Troubleshooting and FAQ

| Exit | What to check |
|---|---|
| 0 | Success. Check the authentication field when inspecting |
| 1 | Paths, permissions, free space, existing destination and pipe errors |
| 2 | Arguments, incompatible options and input size limits |
| 3 | Format, marker, profile, PGN structure or compressed frame |
| 4 | Illegal chess move during v0 replay |
| 5 | Authentication failed. Check credential bytes and archive integrity |
| 6 | Verification failed with missing or undecodable slots. Obtain an intact copy |
| 7 | Missing or invalid credential source, wrong key length or unavailable prompt |

**Why is my PGN so large?** Chess moves carry only a few bits each. Small
archives also pay the full parity cost. See [benchmarks](benchmarks.md).

**Can I edit games in a chess application?** Reformatting may destroy
routing or canonical move text. Preserve the original and make edits to a copy.

**Can I recover a lost key?** No. Parity repairs records only.
