# Independent review brief for experimental v2

See the [internal findings](crypto-audit-internal.md) before assigning external review.

**Status — awaiting external review.** No approval for production data or
stable wire version 2. Use disposable keys and synthetic inputs. Coordinate
findings privately under [SECURITY.md](../SECURITY.md).

## Freeze the review candidate

Record the full commit, clean working tree, SHA-256 of both lockfiles,
compiler, target triple, CPU features, OS and enabled features. Archive
the source with `git archive --format=tar HEAD` and record its SHA-256.
Record any changes since the reviewed revision separately for retest.
Use the [review guide](v2-review.md) for reproduction and limits,
[container specification](format-v2.md) for byte layouts and
[carrier specification](carrier-v2.md) for framing. Document discrepancies
between code, vectors and specifications before deciding which to freeze.

## Trust model

The sender and receiver trust their hosts, key source, OS randomness and
temporary storage. An intermediary can observe, replace, reorder, truncate,
duplicate or remove games and recompute public checksums. Evaluate file
confidentiality and acceptance of altered plaintext under a secret key.
Sender identity, freshness, availability, traffic analysis resistance and
plausible deniability are outside these claims. Length and layout leak.
v0 and 0x82 provide no cryptographic protection.

## Questions requiring independent disposition

| Boundary and source under crates/ | Review decision requested |
|---|---|
| shachofen-v2/src/encrypted.rs | Review HKDF context separation, salt reuse under RNG rollback, shared Argon2 salt prefix, per-file counter bounds and enforceable master-key and AEAD usage limits. |
| Same module and shachofen-cli/src/draft.rs | Assess Argon2id parameters and salt generation, raw versus derived key separation, credential byte handling, RNG errors, key copies and erasure on every exit. Include dependency-owned state. |
| shachofen-v2/src/lib.rs and encrypted.rs | Independently derive canonical AAD including zeroed local checksums. Verify binding of profile, size, order, index and final length, including the authenticated empty record. Account for exact EOF. |
| shachofen-v2/src/encrypted/ecc.rs | Trace authentication before and after repair. Explain acceptance with unauthenticated parity, padding and missing slots. Evaluate error distinctions observable to callers. Review erase and its unsafe code on supported architectures. |
| shachofen-carrier/src/archive.rs and shachofen-cli/src/draft.rs | Trace marker handling, format selection, duplicate segments, untrusted inspection metadata, resource limits and failure before output. Separate explicit legacy decoding from auto mode. |
| shachofen-cli/src/draft/{storage,compression}.rs | Verify staging, file permissions, cleanup, stdout and atomic publication boundaries. Assess compression length leakage, frame termination, declared size, memory and disk budgets. |
| Cargo.lock and feature graph | Review actual AEAD, KDF, randomness, zeroization, Zstd and erasure implementations, platform dispatch and fallback paths. Include native dependencies and timing assumptions. |

## Evidence and acceptance

Run the [review guide](v2-review.md) verification commands. Compare both independent generators
with committed bytes using a shell with pipe failure propagation.

```bash
set -eo pipefail
python3 tools/v2_vectors.py | cmp - crates/shachofen-v2/tests/vectors.hex
python3 tools/v2_encrypted_vectors.py --archives | cmp - crates/shachofen-v2/tests/archives.hex
python3 tools/v2_encrypted_vectors.py --tags | cmp - crates/shachofen-v2/tests/multirecord.hex
python3 tools/v2_encrypted_vectors.py | cmp - crates/shachofen-v2/tests/encrypted.hex
cargo tree --locked -p shachofen-cli --features v2-draft -e features
```

The [repository vectors](test-vectors.md) cover 0x82 and 0x87–0x8A.
Ask the external reviewer to independently reproduce the partial group and compressed empty input.
Keep the compressed frame fixed when comparing encryption across encoders.

Run **Extended v0 checks** manually for decode and pgn. Each gets six
four-hour jobs. Run the four [draft targets](fuzzing.md) separately.
For a continuous day use `bash tools/fuzz-review.sh --evidence decode 86400` and repeat
for each required target. Keep the environment file, log, exit status and
any failure artifacts privately. Count completed duration only. Exclude
cancelled jobs and duplicate retries. Confirm the final DONE line, elapsed
time and nonzero execution count. The encrypted harness uses a raw key.
These runs do not establish passphrase, compressed CLI or side-channel coverage.

Request a signed report identifying reviewers, independence, scope, exclusions,
methods, findings by severity, affected revisions, impact, supporting evidence,
remediation and residual risks. Track each finding to a fix commit, regression
test and independent retest or explicit documented risk acceptance. Require
a written decision on nonce lifetime and format changes before freezing bytes.
Keep the [v1 gates](v1-criteria.md) separate from the cryptographic sign-off.
