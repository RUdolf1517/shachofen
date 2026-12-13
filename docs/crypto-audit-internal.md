# Internal cryptographic review of experimental v2

**Implementation update.** This report describes the retired 0x83–0x86
profiles at the commit below. The [new draft](format-v2.md#file-key-and-counter)
implements per-file HKDF keys and data counters. Its vectors replace the old
fixtures. Independent validation and key usage limits are still pending.

**Decision — retain draft status.** Review of production sources at
`72c2d1073b76e03868fa16bd544fcf46977b6957` plus local test-only additions.
The nonce policy needs a design decision before wire freeze. No observed
nonce collision or demonstrated plaintext disclosure is claimed.
This review does not satisfy the [independent review requirement](crypto-audit.md).

## Release blocker — key and nonce lifetime

In [encrypted.rs](../crates/shachofen-v2/src/encrypted.rs),
`Credential::key` copies the raw key directly. Both `encrypt` and
[Encoder::write](../crates/shachofen-v2/src/encrypted/ecc.rs) obtain OS
randomness and propagate failures. Each file has a random 96-bit starting
value. `Profile::nonce` adds the record index modulo 2^96. Distinct indices
within one file remain distinct even across wrap because indices fit in
32 bits. Empty files consume one nonce. Parity does not consume AEAD nonces.

Across files using the same raw key and suite, independently uniform
starting values produce overlapping ranges with probability
`(a + b - 1) / 2^96` for two files with a and b records. Exactly that many
relative offsets cause intersection. For F files of at most n records,
a union bound is `min(1, F(F-1)(2n-1) / 2^97)`. For 2^20 files of 2^14
records each this is below 2^-42. This is an illustration of overlap only,
not a safe usage limit or a forgery bound. RNG rollback invalidates the
independence assumption. Password mode derives a key from a fresh 128-bit
salt and requires a separate analysis.

[ChaCha20-Poly1305, RFC 8439 §2.8](https://www.rfc-editor.org/rfc/rfc8439.html#section-2.8)
requires uniqueness under a key. The current file allocation does not
enforce it. [NIST SP 800-38D §§8.2–8.3](https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication800-38d.pdf)
defines GCM IV constructions and a 2^32 aggregate encryption invocation
limit where §8.3 applies. Count data records across all writers sharing
a key. The example above would use 2^34 invocations. A random file base
plus record offset needs its own justification even below that ceiling.

**Acceptance criteria.** Specify a versioned per-file key schedule with
domain separation by format and suite, a unique file context and deterministic
record counters, or document an equivalent enforceable allocation scheme.
Quantify file-context collision risk, total blocks and verification attempts.
Cover concurrent writers, restored state and rotation. Obtain independent
review and publish new vectors before changing the wire. For experiments
use a fresh synthetic key per file and suite.

## Other review results

| Area | Evidence and remaining work |
|---|---|
| Authentication | Profile::aad binds all 64 global bytes and 12 local bytes followed by eight zeros. Both suites use full 16-byte tags. CRC fields support error detection only. The empty record binds the header. Require independent vectors for the ECC and compression profiles before freeze. |
| Passwords | Credential::key uses Argon2id v19, 64 MiB, three passes, one lane and 32 output bytes. The [RFC 9106 §4](https://www.rfc-editor.org/rfc/rfc9106.html#section-4) second recommendation uses four lanes. Document the one-lane choice and benchmark on supported systems. A parameter change alters compatibility. The CLI accepts even a one-byte password. Length validation provides no entropy guarantee. |
| Repair | Archive::decrypt_with_repairs authenticates data, checks recovered padding, authenticates repairs and rechecks records on release. Parity integrity and availability are outside the plaintext guarantee. Verify any custom Records implementation provides stable reads across passes. |
| Output | The immutable slice decoder verifies before release. A second-pass I/O failure may leave partial output. The [CLI unpacker](../crates/shachofen-cli/src/draft/compression.rs) stages the frame output, checks original length and EOF, and limits the window. Temporary storage may hold plaintext. Compression exposes stored length. Keep it optional. |
| Secret handling | SecretBox and Zeroizing cover owned key material, Argon2 workspace and selected buffers. This does not establish erasure of compiler copies, dependency state, terminal input, OS buffers or temporary storage. Review these on each supported platform. |

## Historical test scope and limits

Local results on Linux x86_64 with Rust 1.88 and Python cryptography 51.0.1
were 25 tests passed, zero failures, both fixture comparisons identical
and Clippy clean with warnings denied.

The old 0x83 check compared tags for a 4,096-byte first record and a
17-byte tail with nonce wrap. The local test additions were outside the
base commit. The current [vector procedure](test-vectors.md) checks the
replacement profiles and cannot reproduce the old schedule. See the
[review register](findings.md) for the status of each follow-up.

This is a source and interoperability review. It excludes formal proof,
timing measurements, dependency implementation audits, platform-specific
memory inspection and independent external sign-off. Long fuzz runs are
tracked separately and are not evidence of cryptographic security.
