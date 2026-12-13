# Review register

Applies to the working draft. IDs remain stable across revisions.
The [internal assessment](crypto-audit-internal.md) describes the previous
schedule. The [external brief](crypto-audit.md) defines independent review.
No entry has external sign-off.

| ID | Status and responsible role | Required evidence to close |
|---|---|---|
| K1 | Per-file derivation implemented, cryptographic reviewer pending | Review [schedule](format-v2.md#file-key-and-counter), counter and context tests, all [vectors](test-vectors.md) and RNG rollback assumptions |
| K2 | Open, protocol maintainer | Quantified limits per suite, across writers and over a master key lifetime. Document enforcement and rotation |
| K3 | Open, performance maintainer | Argon2id calibration on supported systems and reviewed lane-count decision |
| K4 | Partial, platform reviewers | Assess secret copies, HKDF and cipher state, temporary storage, stdout and operating system retention |
| K5 | Open, dependency reviewers | Record exact versions, native and unsafe code review including erase and Zstd, target dispatch and timing assumptions |
| K6 | Partial, codec maintainer | Cross-check repair, format routing and error distinctions on each platform. Include the [partial-group fixture](test-vectors.md) |
| K7 | Pending, independent reviewer | Signed scope, findings, fixes or accepted residual risks and retest report tied to the release candidate |

For each change record the affected and fixed commit IDs, regression test,
evidence location, reviewer, decision and date. Keep sensitive details in
the private reporting channel. Reopen entries when dependencies, key
derivation or the relevant platform assumptions change. A local passing
test establishes only its tested behavior.
