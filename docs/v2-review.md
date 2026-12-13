# Experimental v2 review guide

**Synthetic data only.** This is an unpublished M5 build. The default CLI
still supports v0 alone. The feature exposes the [0x83 and 0x84 profiles](format-v2.md)
and [chess carrier](carrier-v2.md). Draft bytes may change. The stable wire
version 2 is reserved pending independent review.

## Reproduce a round trip

Run these commands from the repository root in a fresh test directory within
the checkout or choose unused paths. Use a disposable 32-byte binary key.

```sh
cargo build --locked -p shachofen-cli --features v2-draft
demo=$(mktemp -d)
head -c 32 /dev/urandom > "$demo/key"
printf 'sample' > "$demo/input"
bin=target/debug/shachofen
"$bin" encode --format v2 --key-file "$demo/key" --chunk-size 4096 --ecc 1 "$demo/input" "$demo/games.pgn"
"$bin" inspect --format v2 "$demo/games.pgn"
"$bin" inspect --format v2 --key-file "$demo/key" "$demo/games.pgn"
"$bin" decode --format auto --key-file "$demo/key" "$demo/games.pgn" "$demo/output"
cmp "$demo/input" "$demo/output"
```

- Use explicit `--format v2` to encode. Default settings use ChaCha20-Poly1305,
  64 KiB chunks and two parity records per eight data slots. Use `--aes` for
  AES-256-GCM and `--ecc 0` to omit parity. Even a short file pays for full
  parity shards. The CLI has no plaintext v2 mode or compression.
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

The CLI caps input at 8 MiB plaintext or 256 MiB PGN, 4096 records and
64 MiB per PGN segment including lookahead. File encoding uses the open
file's length. Stdin is staged in a bounded zeroizing buffer. Reading buffers
one text segment at a time. Binary records and repairs still occupy memory
proportional to archive size. Do not rely on large archives fitting these
limits. The draft leaks exact input length and group layout. Changing game
formatting can invalidate a segment. ECC can repair a bounded number of
erasures but cannot prevent deletion, replay or denial of service.

## Verification

```sh
cargo fmt --all --check
cargo test --locked --workspace
cargo test --locked --workspace --all-features
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo audit
cargo audit -f fuzz/Cargo.lock
cargo deny --all-features --locked check
mkdir -p fuzz/corpus/carrier
cp crates/shachofen-carrier/tests/vector.pgn fuzz/corpus/carrier/
for target in container encrypted carrier ecc; do
  cargo +nightly fuzz run "$target" -- -max_total_time=60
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
- Resolve compression, large-file streaming and final format negotiation.
  Revisit the CLI limits and the distinction between authentication and
  erasure failures. Validate compatibility against the previous release.
- Follow the [release sequence](roadmap.md#144-release-order-tags-and-artifacts)
  after the v1 gate, including signed tags, checksums and published binaries.
