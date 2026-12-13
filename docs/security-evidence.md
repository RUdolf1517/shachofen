# Internal evidence for the encrypted draft

Scope covers the working changes based on d92f267, Linux x86-64, Rust
1.88.0. This record identifies the reviewed configuration. Release approval
requires independent review and fresh evidence for the final commit.

## File keys and bounds

The [library](../crates/shachofen-v2/src/encrypted.rs) enforces the same
encrypted size limits on writes and on input headers even if callers allow
more. [The archive encoder](../crates/shachofen-v2/src/encrypted/ecc.rs)
checks before emitting segment zero. For 0x89 and 0x8A the library sees
stored bytes. The CLI separately validates the authenticated original
length and frame. No byte layout or KDF parameter changed. Previously
accepted oversized library inputs now fail. Keep the original reader when
migrating such experimental data.

For one encoding, let L be the stored length and N the number of data
records. L ≤ 1,090,519,040 bytes and N ≤ 266,240. The zero-length record
uses counter zero once. For a block size B the sum of rounded-up payload
block counts across records is at most ceil(L/B) + N − 1. This accounts
for arbitrary allowed chunk sizes. Parity records use no file-key counters.

| Suite | Conservative count per encoding |
|---|---|
| AES-256-GCM | Up to 68,423,679 payload blocks of 16 bytes. GHASH also processes six AAD blocks and one length block per data record |
| ChaCha20-Poly1305 | Up to 17,305,599 payload blocks of 64 bytes plus one Poly1305 key block per data record |

One binary read performs at most 2N tag checks. An archive read can also
check a reconstructed record, giving at most 3N or 798,720 checks per
call. These are work counts. They do not constitute a forgery bound or a
limit on repeated calls. See [key policy](key-management.md) and
[design references](crypto-design.md). No released key lifetime is claimed.

## Password calibration

Run `cargo run --release --locked -p shachofen-v2 --example argon2_cost`.
The [benchmark](../crates/shachofen-v2/examples/argon2_cost.rs) alternates
lane counts, discards one warmup each and includes workspace allocation,
derivation and normal drop. It uses public input and no production keys.

On 2026-12-13, Intel Xeon Gold 6230R, two visible CPUs, other validation
jobs active, Argon2id v19, 65,536 KiB, three passes and 32 output bytes:

| Lanes | Samples | Minimum ms | Median ms | Maximum ms |
|---|---:|---:|---:|---:|
| 1 | 7 | 589.442 | 635.011 | 720.284 |
| 4 | 7 | 504.047 | 597.954 | 1123.396 |

The ranges overlap. The run cannot establish a speed advantage or equivalent
resistance to guessing. Retain one lane for the existing vectors and readers.
[The second RFC 9106 recommendation](https://www.rfc-editor.org/rfc/rfc9106.html#section-4)
uses four lanes. A lane change requires a distinct profile or KDF ID.
Repeat on idle release targets before deciding on a stable profile.

## Secret handling and temporary storage

Raw key extraction borrows the guarded credential. Password input copies
from a guarded CLI buffer into a pre-sized secret allocation. This avoids
shrinking a populated vector during conversion to a boxed slice. The
Argon2 workspace uses fallible reservation and normal-drop clearing. The
derived master leaves scope after HKDF extraction. CLI staging uses guarded
plaintext transfer buffers. Callers remain responsible for their own copies.

The [scratch file helper](../crates/shachofen-cli/src/draft/storage.rs)
checks the open Unix descriptor for zero directory links and private mode
before writes. A filesystem unable to supply these semantics fails closed.
The final named destination uses a separate atomic publication path.
On Windows tempfile 3.27.0 requests no sharing and delete-on-close in
`src/file/imp/windows.rs`. Windows ACL and cleanup behavior still need
runtime evidence. No physical erasure, swap protection, crash cleanup or
clearing of all third-party state is guaranteed.

## Dependency review

The workspace lock SHA-256 is
`64432073fe77dcde60a06bd714bd63d58405e55c195ef6dc872a7843b001fd74`.
The fuzz lock SHA-256 is
`f6444a58f9dcedae723fd7e7f625bf10d39e2599994f45609f5a441acdfcc803`.
RustSec snapshot `9af89d8dc6de67777f9d58b78106c8add835ea2b` had 1,641
advisories. cargo-audit reported zero matches for 179 workspace and 67
fuzz dependencies. cargo-deny passed advisories, bans, licenses and sources
with duplicate-version warnings for getrandom, r-efi, rand_core,
windows-link and windows-sys. The [fuzz policy](../fuzz/deny.toml) separately
checks the unpublished harnesses with versioned local dependencies. Its
NCSA exception applies only to the LLVM runtime bundled by libfuzzer-sys
0.4.13. The main workspace license policy is unchanged. Keep vendor
notices and re-review the exception on version changes. Refresh both
audits before release.

The three direct MAC dependencies select cleanup features on packages
already in the graph. The local Linux draft release executable measured
2,841,688 bytes versus 2,837,312 for d92f267. The 4,376-byte difference
includes all hardening changes and build differences.

| Locked implementation | Local inspection and limits |
|---|---|
| argon2 0.5.3, secrecy 0.10.3, zeroize 1.9.2 | Checked caller-supplied block memory and secret ownership. Normal drop does not cover abort |
| hkdf 0.12.4, hmac 0.12.1, sha2 0.10.9 | Reviewed input boundaries and context. Internal hash state erasure remains unverified |
| aes-gcm 0.10.3, aes 0.8.4, ghash 0.5.1, polyval 0.6.2 | Enabled zeroize features for intermediate key material and supported backends. POLYVAL PMULL cleanup and dispatch behavior preclude a blanket guarantee |
| chacha20poly1305 0.10.1, poly1305 0.8.0 | Checked key drop and enabled MAC state clearing. Target-specific timing review remains open |
| erase 4.0.0 | No simd-accel feature in this build. Reviewed the equal-length guards, empty handling, four-byte loop and scalar remainder in galois_8.rs. Raw-pointer loops remain in third-party code |
| zstd 0.13.6, zstd-safe 7.4.2, zstd-sys 2.2.0+zstd.1.6.0 | Reviewed the single-frame, window, size, EOF and staging boundary. Native C implementation and internal buffers require separate review |

## Reproduce

```bash
set -eo pipefail
cargo tree --locked -p shachofen-cli --features v2-draft -e features
cargo audit
cargo audit -f fuzz/Cargo.lock
cargo deny --all-features --locked check
cargo deny --manifest-path fuzz/Cargo.toml --config fuzz/deny.toml --locked check
cargo test --locked --workspace --all-features
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo check --locked --manifest-path fuzz/Cargo.toml --bins
```

Check the [independent Python vectors](test-vectors.md) and repeat the
[platform tests](v2-criteria.md). The Unix scratch and CLI cleanup tests
must run on Unix. The [register](findings.md) distinguishes local results
from external sign-off.

## Local interoperability results

All 16 [cross-build cases](test-vectors.md#cross-build-compatibility) passed
between the Linux d92f267 release-mode draft binary and the hardened build.
All Python fixture comparisons matched. The comparison covers synthetic
archives within the bounds above. The release-mode binary hashes were
`25f7f02e3b5f7004ad539be5951b8b5cc02d1153482999c68dd22778f358b971`
and `c4a226648d741a0d5691b5689c287bbea35b1c080597b869cd353251246b333f`
respectively.

Run default and all-feature tests sequentially or use separate Cargo target
directories. Parallel invocations can replace the CLI executable underneath
an integration test. The default CLI should reject v2 as unsupported even
when the adjacent feature-enabled build can process it.

Final local checks passed 62 default workspace tests and 72 all-feature
workspace tests. The release-mode subset passed 50 tests with
`cargo test --locked --release -p shachofen-v2 -p shachofen-cli --features v2-draft`.
These suites overlap. Clippy, rustfmt, all six fuzz target builds and local
documentation link checks passed. Long-running fuzz and platform results
for the previous revision do not count as validation of this change.
