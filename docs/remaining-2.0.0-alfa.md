# Shachofen 2.0.0-alfa and the work remaining before a stable release

**Use synthetic data only.** This preview has no independent cryptographic
assessment. Keep the original data and the exact reader version used for
each experimental archive. The tool version does not freeze the v2 format.

The Linux x86-64 GNU binary includes the experimental `v2-draft` feature.
**The CLI writes public v0 PGN by default.** To encrypt, select
`--format v2` and provide [credentials](user-guide.md#encrypted-experiment).
Python and Node.js require the [SDK](sdk.md) and its matching
`shachofen-bridge`. The Python package version is `2.0.0a0`. Each client
allows four concurrent operations by default.

## Local validation

Both tests passed on Linux x86-64 with Rust 1.88.0. Each run uses fresh
test data or credentials. One GiB equals 1,073,741,824 bytes.

| Path | Input | Result |
|---|---|---|
| Rust binary profile 0x87 without compression | 1 GiB of random bytes | Recovered length and SHA-256 matched the input. Ciphertext occupied 1,074,331,712 bytes |
| CLI PGN profile 0x8A with compression and error correction | 1 GiB of zeros | The decoded stream matched the input byte for byte |

The first test needs more than 1 GiB of available memory for ciphertext.
The second needs temporary disk space. Run both from the repository root.

```bash
cargo run --locked --release -p shachofen-v2 --example check_gib
cargo build --locked --release -p shachofen-cli --features v2-draft
bash tools/stream-profile.sh target/release/shachofen 0x8A zeros 1073741824
```

These tests do not cover a 1 GiB random payload in PGN. The
[message API](sdk.md) has a separate **8 MiB limit**. See also the
[18 earlier CLI samples](compressed-zeros.csv).

## Open issues

| Issue | Current constraint | Evidence needed to close |
|---|---|---|
| [#11 Desktop](https://github.com/RUdolf1517/shachofen/issues/11) | Linux GNOME Keyring passed. CI exercises native Python stores across three OS families. Electron uses a test double | Restart recovery, locked-store failures, permissions and cleanup on each platform |
| [#12 CI](https://github.com/RUdolf1517/shachofen/issues/12) | The default CLI build excludes v2. All-feature builds and SDK packages have separate checks | Verify [CI](../.github/workflows/ci.yml) and [candidate archives](../.github/workflows/candidates.yml) at the same commit |
| [#13 Sustained fuzzing](https://github.com/RUdolf1517/shachofen/issues/13) | Two of six decode jobs failed. Duration records for the full suite are incomplete | Investigate failures privately and retain [repeat run evidence](fuzzing.md). Report aggregate parallel hours separately |
| [#14 Resource tests](https://github.com/RUdolf1517/shachofen/issues/14) | The two 1 GiB tests cover part of the matrix. Random PGN runs require extended dedicated runner time | Repeat the [matrix](benchmarks.md) three times per profile and input type, measuring memory, disk and time in isolation |
| [#15 Decisions K1–K6](https://github.com/RUdolf1517/shachofen/issues/15) | Shared key budgets, Argon2id calibration and native dependency review remain incomplete across platforms | Record decisions and measurements in the [review register](findings.md) |
| [#16 Independent review](https://github.com/RUdolf1517/shachofen/issues/16) | An independent reviewer has yet to assess the implementation | Submit a frozen revision with the [review brief](crypto-audit.md), obtain a signed report and retest fixes |
| [#17 Distribution](https://github.com/RUdolf1517/shachofen/issues/17) | Linux x86-64 packages passed local checks. The alpha tag is unsigned and independent rebuilds are pending | Compare builds and dependency inventories, test clean installs and verify release signatures under the [release procedure](release-process.md) |

The [alpha release](https://github.com/RUdolf1517/shachofen/releases/tag/v2.0.0-alfa)
now includes a Sigstore signature for SHA256SUMS. [Verify the signed
manifest](release-process.md#sigstore-release-checksums) before checking
package hashes. The [v1](v1-criteria.md) and [stable v2](v2-criteria.md)
gates remain open.
