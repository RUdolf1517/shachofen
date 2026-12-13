# Encrypted release acceptance criteria

**Status — open.** The current IDs are experimental. A passing development
build is insufficient for release. Apply these checks to one frozen source
revision and record the commit, toolchain, lock hashes, target, features,
logs, reviewer and date for every item. Missing evidence leaves an item open.

| Gate | Pass condition | Evidence to attach |
|---|---|---|
| Compatibility | [v1 gate](v1-criteria.md) completed, previous release and golden v0 corpus verified | CI and installed binary results for each release target |
| Format | Approve exact stable ID, byte layout, migration and compatibility policy after review | Signed specification revision and [vectors](test-vectors.md) for all shipped profiles |
| CI | Format, Clippy, default and all-feature tests pass on Linux, macOS and Windows with pinned and stable Rust | [CI](../.github/workflows/ci.yml) run plus separate all-feature logs at the candidate SHA |
| Authentication | Empty, boundary, multiple group and password cases pass for both suites. Wrong credentials or unrepairable data produce no published plaintext | Rust and independent implementation comparisons, CLI file and stdout tests |
| Damage | Correctable erasures restore exact bytes. Ambiguous routing fails. Optional parity loss with intact data may succeed. Confirm exit codes and rejection of retired profiles | Test results with expected output hashes and repair indices |
| Compression | Empty and incompressible data round-trip. Reject invalid length, window, truncation, extra frames and trailing bytes | CLI and library tests, staged output and disk failure checks |
| Resources | Review measured time, RSS, disk, size and failure behavior for all supported targets and CLI limits | [Benchmark matrix](benchmarks.md) and explicit approved budgets |
| Fuzzing | Complete the [campaign](fuzzing.md) for all six targets. Resolve and replay every crash | Logs, corpus provenance, regression references and duration per target |
| Supply chain | Both lockfiles audited, license policy checked, native components inventoried and unsafe dependencies reviewed | Advisory snapshot, denial policy log, component inventory and decisions |
| Independent review | Resolve [K1–K7](findings.md) with documented approval of any residual risk | External report and retest against the candidate |
| Distribution | Verify help, guides, migration, signed tags, rebuilt artifacts and checksums | [Release record](release-process.md) with platform results and approval |

Changes after approval require recording the diff, rerunning affected checks
and obtaining renewed review for security-sensitive changes. No stable
identifier or release tag is assigned by this checklist.
