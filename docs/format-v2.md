# Format v2 — internal container drafts

Use synthetic data only. This specification governs the following unpublished
profiles. Pair it with the [carrier specification](carrier-v2.md) for PGN.

| ID | Purpose | Flags | Public CLI |
|---|---|---|---|
| 0x82 | Plaintext binary prototype | 0 | No |
| [0x87](#encrypted-draft-0x87) | Encrypted data | 1 | Draft, ECC disabled |
| [0x88](#erasure-coded-draft-0x88) | Encrypted data with parity | 3 | Draft default for explicit v2 |
| [0x89](#compressed-drafts-0x89-and-0x8a) | Compressed encrypted data | 5 | Draft, compression and no ECC |
| [0x8A](#compressed-drafts-0x89-and-0x8a) | Compressed encrypted data with parity | 7 | Draft, compression and ECC |

See [vectors](test-vectors.md) and [migration](user-guide.md#compatibility-and-migration).
The rules through the plaintext checks apply to 0x82 unless inherited below.

## Plaintext draft 0x82
This is the V2-M0/M1 experiment from [the roadmap](roadmap.md#13-format-v2--encrypted-authenticated-error-corrected-post-10).
It operates on binary streams before conversion to chess games. The unpublished
`shachofen-v2` crate is deliberately absent from the default CLI build.
**Every byte is public and replaceable. Use synthetic data only.** No release
reader should accept this draft as format 2.

### Trust boundaries

Assume a reader receives arbitrary bytes from an adversary who can remove,
reorder or rewrite any record and recompute all checksums. The current checks
detect framing errors and accidental corruption. They cannot establish origin,
prevent deliberate modification or hide contents. The caller supplies a maximum
payload size and must separately bound processing time and output storage.
Do not publish streamed output before success. A later error can leave a
verified prefix in the destination. Use a disposable destination and commit
only after successful decode, flush and close.

The encrypted profiles target confidentiality and modification detection
against a party without the key. They assume trusted endpoints and randomness.
They cannot conceal the presence of the carrier, timing, game count or approximate
length. Key compromise and loss have no recovery mechanism in this design.

### Canonical byte stream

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

### Profile boundaries

Only 0x82 uses these plaintext offsets and the record-free empty encoding.
The encrypted profiles below define their own authenticated empty record,
key schedule and length rules. Wire review is pending. The [carrier](carrier-v2.md)
defines game boundaries. See [migration](user-guide.md#compatibility-and-migration)
before switching builds.

### Reproducible checks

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

## Encrypted draft 0x87

Experimental binary API in `shachofen_v2::encrypted`. Use synthetic inputs.
External review is pending. Profile 0x87 has no parity or compression.
The optional CLI supports password prompts and the four encrypted profiles.
Readers reject unrecognized profiles without fallback.

### Encoding

Use the M1 little-endian layout and CRC32C conventions with these changes.

| Global offset | Value |
|---:|---|
| 4 | 0x87 |
| 5 | 1 (encrypted only) |
| 6 | 1 for ChaCha20-Poly1305 by default, 2 for AES-256-GCM |
| 7 | 0 for a raw 32-byte key, 1 for Argon2id |
| 12 | max(1, ceil(L / S)) |
| 32 | 28 fresh random bytes of file salt for both credential types |

The current draft readers and writers limit 0x87 and 0x88 to 1 GiB.
For 0x89 and 0x8A the stored limit is 1,040 MiB including the prefix.
The CLI checks decompressed size separately. These are implementation
limits. The plaintext experiment retains its own caller-supplied limit.

Password files and library credentials contain 1–4096 bytes without normalization or trimming.
Argon2id v19 uses 65536 KiB, three iterations, one lane and a 32-byte result.
The KDF is fixed by the profile. The caller must supply the matching credential
type. Raw key readers require exactly 32 bytes including any whitespace.

Each record stores the 20-byte local header, B ciphertext bytes and a detached
16-byte tag, in that order. Both length fields equal B. Empty files have one
record with index and lengths zero, authenticating the global header even when
there is no plaintext. The record offset is 64 + i × (36 + S).

### File key and counter

Drafts 0x87–0x8A retire 0x83–0x86. Readers reject the previous versions
without fallback. Recover old synthetic data with its original build before
re-encoding. The 64-byte header and record sizes are unchanged.

Obtain the entire 28-byte salt from the OS for each encode and abort on
RNG failure. Use the raw key or the Argon2id result as input key material.
Argon2id uses the first 16 bytes of the file salt. Run both extract and
expand from [RFC 5869](https://www.rfc-editor.org/rfc/rfc5869.html) once
per file after finalizing the layout, with half-open byte ranges below.

```text
PRK = HKDF-Extract-SHA256(global[32..60], input_key_material)
info = ASCII("Shachofen/v2/file-key") || global[4..8]
file_key = HKDF-Expand-SHA256(PRK, info, 32)
nonce_i = LE32(i) || eight zero bytes
```

The label has no terminator. The four context bytes are profile, flags,
suite and credential type. Index data records from zero across the entire
file, including the empty record. Never restart at a group boundary.
Parity consumes no nonce. Treat the derived key as single-file only.
For F independent uniform salts the probability of a repeated salt is at
most F(F−1)/2^225. This bound excludes RNG rollback, derived-key collisions
and AEAD usage limits. Review these separately before release.

### Associated data and verification

For both suites, AAD is the full 64-byte global header including its checksum,
then the first 12 bytes of the record header, then eight zero bytes.
This breaks a dependency cycle. The ciphertext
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
copies or dependency-owned state.

### Reproduction

The test-only generator uses Python cryptography 44 or later with Argon2id.
The fixtures include empty and nonempty ChaCha20-Poly1305, AES-256-GCM and a
passphrase case. The generator uses deterministic synthetic randomness only.

```sh
python tools/v2_encrypted_vectors.py --tags | diff - crates/shachofen-v2/tests/multirecord.hex
python tools/v2_encrypted_vectors.py | diff - crates/shachofen-v2/tests/encrypted.hex
cargo test --locked -p shachofen-v2
cargo +nightly fuzz run encrypted -- -max_total_time=30
```

The fuzz target uses a public test key and checks that rejected inputs produce
no output. Password verification is exercised separately in deterministic tests.

## Erasure-coded draft 0x88

This internal profile combines encrypted records with the [M3 chess
carrier](carrier-v2.md). Use synthetic data only. The [experimental CLI](v2-review.md) is available behind a build feature.
There is no release compatibility guarantee.

### Layout

Start with the 0x87 encrypted layout. Set byte 4 to 0x88, byte 5 to 3
(encryption and ECC), little-endian u32 at offset 24 to k (1 through 16)
and offset 28 to m (1 through 8). Recompute the global checksum before
encrypting. This binds the group parameters to every data tag. Defaults
are k = 8, m = 2. Selecting zero parity emits unmodified 0x87.

N counts data records including the authenticated empty record. Store all N
data records first. Append m parity records for every group of k data records.
Group g uses parity indices N + g × m through N + (g + 1) × m − 1. Reject
totals beyond u32. The 64-byte global header has no parity protection.

Each shard has S + 36 bytes, with S the configured plaintext chunk size.
A data shard contains its local header, ciphertext and tag, then implicit
zeros. Fill unused slots in the last group with known all-zero shards.
Never transmit those slots. Encode systematically over GF(256) with modulus
0x11d using erase 4. The generator is a Vandermonde matrix
with rows evaluated at 0 through k+m−1 multiplied on the right by the inverse
of its top k rows. Each parity record has a 20-byte local header with both
lengths equal to S + 36 and standard CRCs, followed by the parity shard.
There is no parity AEAD tag. Total parity storage is ceil(N/k) × m × (S+56)
bytes before conversion to games. Even an empty input incurs a full parity
group if enabled.

### Recovery

Segment 0 contains the global header. Slot i occupies segment i+1. Retain
absent slots as None, preserving indices. Reject ambiguous routing, including
duplicate starts, reordered segments and out-of-range IDs. A damaged move
or missing game can invalidate a whole segment. Broken routing tags or a
damaged global header can prevent recovery of the archive.

Verify each data record against its expected position, length, CRCs and AEAD
tag. If any data fails, check parity framing and CRCs and count invalid or
absent records in that group. More than m erasures returns an error listing
the failed indices in the first unrecoverable group. Verify zero padding,
framing, CRCs and AEAD again on every reconstructed data shard. A deliberately
forged parity shard with a valid CRC may prevent recovery. No alternative
subsets are searched. Parity is dispensable when all data verifies.

### API and limits

1. Call shachofen_v2::encrypted::ecc::encrypt with a Header, Suite, Credential
   and Layout. Pass the Archive to shachofen_carrier::archive::write.
2. Bound the input text size before calling shachofen_carrier::archive::read.
   Set both maximum plaintext bytes and maximum record count. Header fields
   are untrusted until the data tags have been verified.
3. Call Archive::decrypt with the expected credential and plaintext limit.
   Success returns reconstructed data indices. No plaintext is written before
   all groups verify. Stage output separately to handle write errors.

The in-memory API retains ciphertext and parity in memory, plus repaired records during
verification. Temporary Reed–Solomon buffers scale with one group. Caller-owned
PGN input can be substantially larger. For file-backed operation use `Encoder::write`,
`archive::read_into` and `Archive::decrypt_with_repairs` with an append-only
`Records` store. Empty slots must stay at the same indices across reads.

### Checks

```sh
cargo test --locked -p shachofen-v2 --test ecc
cargo test --locked -p shachofen-carrier --test archive
cargo +nightly fuzz run ecc -- -max_total_time=30
```

Tests cover every pair of missing slots in an 8+2 group, a separate 2+2 field
calculation, partial groups, multiple groups, valid-CRC forged parity, PGN
loss and rejection without output. The fuzz harness mutates a synthetic
encrypted archive and checks for exact recovery or an empty destination.

## Compressed drafts 0x89 and 0x8A

The optional CLI flag `--compress` selects 0x89 (flags 5, no parity) or
0x8A (flags 7, with parity). They inherit 0x87 and 0x88 respectively, with
flag bit 2 set before computing the header CRC and authenticating the header.
Uncompressed 0x87 and 0x88 remain unchanged. Reject noncanonical pairs.
Never infer compression from decrypted bytes.

The stored stream is the original length as a little-endian u64 followed by
one standard Zstd frame, even for empty input. Encode at level 3 without
a dictionary. Offset 16 of the global header contains the stored length,
including the eight-byte prefix. Split this stream into fixed-size chunks,
then apply AEAD and optional parity exactly as before. The original length
is encrypted. The compressed length remains observable.

The library returns the authenticated stored stream. The CLI checks all
data tags before parsing the prefix, enforces a 1 GiB original length limit
and an 8 MiB Zstd window, and checks for exact output length and EOF.
Reject skippable frames, concatenation, truncation and trailing bytes.
A single frame improves compression across chunk boundaries at the cost
of random access to the decompressed data. Temporary storage requirements
and failure handling are documented in the [review guide](v2-review.md).
