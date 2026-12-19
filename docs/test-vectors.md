# Reproducible test vectors

Use Python 3.12 from the repository root in an isolated environment.
The generators use public synthetic inputs only. They are separate Python
implementations in this repository. External review remains pending.

```bash
set -eo pipefail
python -m pip install -r tools/requirements-oracle.txt 'cryptography>=44'
python tools/oracle.py selftest
python tools/v2_vectors.py | cmp - crates/shachofen-v2/tests/vectors.hex
python tools/v2_encrypted_vectors.py | cmp - crates/shachofen-v2/tests/encrypted.hex
python tools/v2_encrypted_vectors.py --tags | cmp - crates/shachofen-v2/tests/multirecord.hex
python tools/v2_encrypted_vectors.py --archives | cmp - crates/shachofen-v2/tests/archives.hex
python tools/v2_carrier.py | cmp - crates/shachofen-carrier/tests/vector.pgn
cargo test --locked -p shachofen-v2
cargo test --locked -p shachofen-carrier
cargo test --locked -p shachofen-cli --features v2-draft
```

| Fixture | What to compare |
|---|---|
| [v0 corpus](../tests/fixtures/manifest.json) | Golden payload hashes, ordered moves and game boundaries under the [v0 rules](format-v0.md) |
| [0x82](../crates/shachofen-v2/tests/vectors.hex) | Three whole plaintext streams, one hex line each |
| [0x87](../crates/shachofen-v2/tests/encrypted.hex) | Empty and nonempty raw key cases, both suites and an Argon2id case |
| [Two records](../crates/shachofen-v2/tests/multirecord.hex) | Two concatenated 16-byte tags per suite, indices 0 and 1, lengths 4,096 and 17 |
| [0x88–0x8A](../crates/shachofen-v2/tests/archives.hex) | Three lines in ID order. Each has a global header, data record and optional parity record in space-separated hex |
| [Carrier](../crates/shachofen-carrier/tests/vector.pgn) | Canonical PGN, including tags, blank lines and LF endings |

The archive fixtures use ChaCha20-Poly1305, master bytes 00 through 1f
and a 28-byte salt filled with the profile ID. The 0x88 payload is ASCII
`example`. Compression cases fix the stored bytes to eight zero bytes
and frame `28b52ffd2000010000` for empty input. This avoids dependence
on compressor output choices. The two parity cases use a partial 2+1
group. Right-pad the final parity field to 4,152 bytes with zeros before
checking its CRC. The [Rust test](../crates/shachofen-v2/tests/ecc.rs)
checks authenticated stored bytes, removes the data slot and verifies
reconstruction. CLI tests separately check decompression and file output.

Regenerate only with a reviewed specification change. Inspect differences,
record generator versions, retain old readers for migration and investigate
any mismatch before accepting new bytes.

## Cross-build compatibility

The oracle CI job passes one release-mode draft binary to the checker
to exercise all eight combinations. This checks a single build. For
cross-build evidence supply two separate binaries.

For two trusted CLI binaries built with `v2-draft` that both support
0x87–0x8A, run the [cross-build check](../tools/check_draft_compatibility.py)
with paths to the previous and candidate binaries. Keep them in separate
target directories. The tool uses synthetic random data and disposable
keys in a private directory. The other build inspects each archive with its
key and must confirm the profile ID, cipher, 4096-byte chunks, compression,
parity and successful authentication without repairs. The check compares
recovered bytes in both directions
for both AEAD suites, with and without Zstd and with zero or one parity
record. A mismatch or nonzero CLI exit fails the check. This test does
not apply to retired 0x83–0x86 profiles.

```sh
python tools/check_draft_compatibility.py "$PREVIOUS_DRAFT" "$CANDIDATE_DRAFT"
```
