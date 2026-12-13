# Format v2 — internal container draft 0x82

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
