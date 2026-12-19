# Experimental v2 review guide

See the [independent review brief](crypto-audit.md) for scope and evidence.
See [v2 acceptance criteria](v2-criteria.md) for the release decision.

**Synthetic data only.** This is an unpublished M5 build. The default CLI
still supports v0 alone. The feature exposes the [0x87–0x8A profiles](format-v2.md)
and [chess carrier](carrier-v2.md). Draft bytes may change. The stable wire
version 2 is reserved pending independent review.

## Reproduce a round trip

Run from the repository root. The example creates a private scratch directory. Use a disposable 32-byte binary key. Building the draft requires a C compiler for Zstd.

```sh
cargo build --locked -p shachofen-cli --features v2-draft
demo=$(mktemp -d)
head -c 32 /dev/urandom > "$demo/key"
printf 'sample' > "$demo/input"
bin=target/debug/shachofen
"$bin" encode --format v2 --compress --key-file "$demo/key" --chunk-size 4096 --ecc 1 "$demo/input" "$demo/games.pgn"
"$bin" inspect --format v2 "$demo/games.pgn"
"$bin" inspect --format v2 --key-file "$demo/key" "$demo/games.pgn"
"$bin" decode --format auto --key-file "$demo/key" "$demo/games.pgn" "$demo/output"
cmp "$demo/input" "$demo/output"
```

- Use explicit `--format v2` to encode. Default settings use ChaCha20-Poly1305,
  64 KiB chunks and two parity records per eight data slots. Use `--aes` for
  AES-256-GCM and `--ecc 0` to omit parity. Even a short file pays for full
  parity shards. The CLI has no plaintext v2 mode.
- Add `--compress` on encode to compress the input before encryption.
  Decode and inspect read the profile automatically. Compression may expand
  random data. Avoid combining secrets with attacker-controlled input when
  compressed sizes are observable.
- Encode and decode can read a passphrase from a terminal or a
  `--passphrase-file` containing 1–4096 bytes. Every byte counts, including
  a final newline. Store credentials separately. Lost keys are unrecoverable.
  The draft intentionally omits environment key input.
- Read mode `auto` requires a v2 marker and valid draft header. Missing or
  altered markers never trigger a retry as v0. Use explicit v0 for legacy data.
  Without a marker the default v0 reader cannot reliably identify v2.
- Inspection without credentials reports untrusted metadata and record CRC
  status. Missing includes segments that could not be decoded. CRC excludes
  the tag. Supplying a key checks all data tags and reports repairs. Parity
  is unauthenticated and may be discarded when all data verifies.
- Exit 5 covers failed authentication, including a wrong key. Exit 6 means
  recovery failed with missing or undecodable slots. Exit 7 means the key
  source is absent or invalid. Existing exit codes 1–4 retain their meanings.
  Verified output uses the same atomic file handling as v0.

## Bounds and residual risk

The CLI limits original input to 1 GiB and reserves another 16 MiB for
compression overhead. PGN input is capped at 256 GiB, each segment at
64 MiB including lookahead and the index at 532488 entries. These are
rejection limits, not performance guarantees. PGN conversion is CPU intensive.

Uncompressed regular files stream straight into encryption. Input from stdin
and compressed frames need a temporary file to establish length. The encoder
emits encrypted data as it reads and spools parity. The decoder keeps one
PGN segment and one recovery group in memory plus small per-record indexes.
It stores ciphertext and repairs on disk until authentication succeeds.
Compressed decode also stages the frame and unpacked bytes to prevent a
malformed tail from releasing partial output, even on stdout.

**Use trusted temporary storage.** Temporary files can contain plaintext.
On Unix, scratch files must be unlinked and owner-only before use.
The CLI fails if it cannot establish those conditions. On Windows use
a private temporary directory with restrictive ACLs.
Automatic cleanup does not guarantee physical erasure. Budget disk space
for input, parity, repairs and output. File output is atomic. Discard stdout
if a command fails. The header exposes stored length and group layout.
Changing game formatting can invalidate a segment. ECC can repair a bounded number of
erasures but cannot prevent deletion, replay or denial of service.

## Verification

Install [review tools](../CONTRIBUTING.md#rust-workspace) and follow the
[vector](test-vectors.md) and [fuzzing](fuzzing.md) procedures.

```sh
cargo fmt --all --check
cargo test --locked --workspace
cargo test --locked --workspace --all-features
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo audit
cargo audit -f fuzz/Cargo.lock
cargo deny --all-features --locked check
cargo deny --manifest-path fuzz/Cargo.toml --config fuzz/deny.toml --locked check
set -e
for target in container encrypted carrier ecc; do
  bash tools/fuzz-review.sh --evidence "$target" 60
done
```

The carrier target checks arbitrary text, reassembly and exact recovery of
generated segments. ECC tests cover missing slots, forged parity, tag damage
and CRC status. The CLI tests cover atomic failure, routing, wrong keys,
empty input, passphrase bytes and recovery through PGN.

## Before release

- Obtain independent review of the wire layout, canonical AAD, nonce lifetime,
  key handling, erasure reconstruction and dependency implementations.
  The RS backend changed to erase 4 to remove the transitive lru advisory.
  Review its unsafe internals before freezing the format.
- Complete sustained fuzzing and cross-platform validation. Retain crash
  regressions and evidence against the exact release commit.
- Review whole-stream compression, temporary storage and format negotiation.
  Revisit the CLI limits and the distinction between authentication and
  erasure failures. Validate compatibility against the previous release.
- Follow the [release sequence](roadmap.md#144-release-order-tags-and-artifacts)
  after the v1 gate, including signed tags, checksums and published binaries.
