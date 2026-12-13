# Format v2 — internal container drafts

The plaintext profile uses 0x82. See [encrypted draft 0x83](#encrypted-draft-0x83) for M2.

## Plaintext draft 0x82
This is the V2-M0/M1 experiment from [the roadmap](roadmap.md#13-format-v2--encrypted-authenticated-error-corrected-post-10).
It operates on binary streams before conversion to chess games. The unpublished
`shachofen-v2` crate is deliberately absent from the CLI dependency graph.
**Every byte is public and replaceable. Use synthetic data only.** No release
reader should accept this draft as format 2.

## Trust boundaries

Assume a reader receives arbitrary bytes from an adversary who can remove,
reorder or rewrite any record and recompute all checksums. The current checks
detect framing errors and accidental corruption. They cannot establish origin,
prevent deliberate modification or hide contents. The caller supplies a maximum
payload size and must separately bound processing time and output storage.
Do not publish streamed output before success. A later error can leave a
verified prefix in the destination. Use a disposable destination and commit
only after successful decode, flush and close.

The future encrypted profile targets confidentiality and modification detection
against a party without the key. It assumes trusted endpoints and randomness.
It cannot conceal the presence of the carrier, timing, game count or approximate
length. Key compromise and loss have no recovery mechanism in this design.

## Canonical byte stream

All integers are unsigned little-endian. A stream contains one 64-byte header,
exactly N consecutive records, then EOF. No alignment or trailer. CRC32C uses
reflected polynomial 0x82f63b78, initial and final XOR 0xffffffff. The check
value for ASCII `123456789` is 0xe3069283. For each header checksum, replace
its last four bytes with zeros and include those zeros in the computation.

| Offset | Bytes | Global header |
|---:|---:|---|
| 0 | 4 | ASCII SCHF |
| 4 | 1 | 0x82, reserved here for this draft |
| 5 | 3 | flags, cipher, KDF, all zero |
| 8 | 4 | chunk size S, 4096 through 1048576 inclusive, default 65536 |
| 12 | 4 | N = ceil(L / S), must fit u32 |
| 16 | 8 | original byte length L |
| 24 | 8 | ECC group and parity counts, zero |
| 32 | 16 | salt, zero |
| 48 | 12 | base nonce, zero |
| 60 | 4 | global header CRC32C |

Reject all other values, inconsistent counts and lengths over the caller's
limit before allocating a chunk. Empty input consists of the global header
alone. At index i in [0, N), the record starts at 64 + i × (20 + S) and
contains a 20-byte header followed immediately by B = min(S, L − i × S) bytes.

| Offset | Bytes | Record header |
|---:|---:|---|
| 0 | 4 | i, starting at zero |
| 4 | 4 | plaintext length B |
| 8 | 4 | stored length B |
| 12 | 4 | CRC32C over the B stored bytes |
| 16 | 4 | record header CRC32C |

Derive B from the checked global header. Never use a record field to size a
buffer. Verify the complete expected header before forwarding each record.
The canonical length is 64 + 20 × N + L. Missing, repeated, out-of-order
and extra records fail full decoding. Header::chunks computes the table lazily.
read_chunk checks only the selected record and global header. It can recover
an intact record even if another record has been overwritten in place.

## Review before extending the draft

- Version 2 stays reserved. The v0 parser rejects a Shachofen tag other than
  "0", including in later games. Without the tag, v1 cannot identify arbitrary
  v2 games. A future explicit v2 request must never retry as v0.
- M2 needs a distinct profile. Bind the global and record headers to the AEAD
  tag. Specify how to obtain the ciphertext CRC before finalizing associated
  data without encrypting twice with the same nonce. Resolve nonce byte order,
  counter limits and KDF resource limits with independent vectors.
- The empty M1 stream has no record to authenticate its header. Define an
  authenticated empty representation before enabling encryption.
- M3 must define exact segment termination and game boundaries. M4 must define
  parity indices, final group padding and how to locate missing records.
  The fixed offsets above apply only to this binary draft.
- Compression changes the relation between the two lengths. Define per-record
  decompression limits before assigning a compressed profile. Padding cannot
  hide the exact length if L remains visible.
- Wire review and external cryptographic review remain open. No draft bytes
  are promised to survive the transition to a released reader.

## Reproducible checks

The three hex lines encode empty input, ASCII `123456789` and bytes 00 through
0f at default size. The Python generator uses a bitwise CRC independent of the
Rust table. Run from the repository root.

```sh
python tools/v2_vectors.py | diff - crates/shachofen-v2/tests/vectors.hex
cargo test --locked -p shachofen-v2
mkdir -p fuzz/corpus/container
python - <<'PY'
from pathlib import Path
for i, line in enumerate(Path("crates/shachofen-v2/tests/vectors.hex").read_text().splitlines()):
    Path(f"fuzz/corpus/container/{i}").write_bytes(bytes.fromhex(line))
PY
cargo +nightly fuzz run container -- -max_total_time=30
```

The fuzz target requires accepted streams to re-encode byte for byte.

## Encrypted draft 0x83

Experimental binary API in `shachofen_v2::encrypted`. Use synthetic inputs.
No independent security review, PGN transport, password prompt, release reader,
ECC, padding or compression is available. The profiles are disjoint and never
retry each other. The 1.x CLI has no dependency on this crate.

### Encoding

Use the M1 little-endian layout and CRC32C conventions with these changes.

| Global offset | Value |
|---:|---|
| 4 | 0x83 |
| 5 | 1 (encrypted only) |
| 6 | 1 for ChaCha20-Poly1305 by default, 2 for AES-256-GCM |
| 7 | 0 for a raw 32-byte key, 1 for Argon2id |
| 12 | max(1, ceil(L / S)) |
| 32 | 16 zero bytes for raw keys, otherwise fresh random salt |
| 48 | fresh random 12-byte base nonce |

Password input is a nonempty byte string with no normalization or trimming.
Argon2id v19 uses 65536 KiB, three iterations, one lane and a 32-byte result.
The KDF is fixed by the profile. The caller must supply the matching credential
type. Raw key readers require exactly 32 bytes including any whitespace.

Each record stores the 20-byte local header, B ciphertext bytes and a detached
16-byte tag, in that order. Both length fields equal B. Empty files have one
record with index and lengths zero, authenticating the global header even when
there is no plaintext. The record offset is 64 + i × (36 + S).

The nonce is the low 96 bits of the little-endian base plus the unsigned
record index, serialized little-endian. The public encoder obtains randomness
from the operating system on every invocation and propagates generator failure.
It has no caller-supplied nonce option. Random bases cannot guarantee disjoint
counter ranges across files under a reused raw key. Per-key usage limits and
per-file subkey separation remain open review items before release.

### Associated data and verification

For both suites, AAD is the full 64-byte global header including its checksum,
then the first 12 bytes of the record header, then eight zero bytes.
This draft amends roadmap §13.3 to break a dependency cycle. The ciphertext
CRC is only available after encryption. Canonicalizing both local checksum
fields avoids a second encryption with the same nonce. Store the real CRC32C
of the ciphertext (excluding the tag), then compute the header CRC as in M1.
Both checksums must match on read. The AEAD binds the ciphertext and all
independent record fields. The independent Python vectors fix this convention.

The decoder checks the canonical global header, caller limit and exact wire
length before key derivation. It authenticates every record in an immutable
input slice before a second decryption pass writes any output. This costs a
full resident ciphertext image and two AEAD passes. Temporary plaintext
buffers, owned credentials, derived key storage and the Argon2 workspace are
zeroized on normal drop. Callers own their input and output buffers and must
stage output for I/O failures. No guarantee covers process aborts or other
copies. A future streaming reader needs a separate transactional destination.

### Reproduction

The test-only generator uses Python cryptography 44 or later with Argon2id.
The fixtures include empty and nonempty ChaCha20-Poly1305, AES-256-GCM and a
passphrase case. The generator uses deterministic synthetic randomness only.

```sh
python tools/v2_encrypted_vectors.py | diff - crates/shachofen-v2/tests/encrypted.hex
cargo test --locked -p shachofen-v2
cargo +nightly fuzz run encrypted -- -max_total_time=30
```

The fuzz target uses a public test key and checks that rejected inputs produce
no output. Password verification is exercised separately in deterministic tests.
