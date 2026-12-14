# Review register

Applies to the working draft. IDs remain stable across revisions.
The [internal assessment](crypto-audit-internal.md) describes the previous
schedule. The [external brief](crypto-audit.md) defines independent review.
No entry has external sign-off.

See [local evidence](security-evidence.md) for the precise scope and limits.
The implementation column tracks completed work separately from release decisions.

| ID | Local implementation or verification | Outstanding release decision |
|---|---|---|
| K1 | Per-file HKDF, counter bounds, context tests and [vectors](test-vectors.md) | Independent review of the schedule and RNG assumptions |
| K2 | Enforced per-archive size and record limits, documented [work counts and rotation](key-management.md) | Approve a production master-key lifetime and aggregate verification policy across writers |
| K3 | [Linux calibration](security-evidence.md#password-calibration) and compatibility decision for current profiles | Repeat on other release targets and review lane count before freeze |
| K4 | Guarded credentials, MAC features, checked scratch offsets, private Unix descriptors and output tests | Windows ACL and cleanup tests, other platform checks and third-party memory retention review |
| K5 | Both lockfiles scanned, licenses checked and [selected dependency paths inspected](security-evidence.md#dependency-review) | Independent native, unsafe and timing assessment for target backends |
| K6 | Linux authentication, repair, malformed input, size limits and atomic failure tests | Record all-feature CLI results for the same source on macOS and Windows |
| K7 | [Review brief](crypto-audit.md) ready | Independent signed report and retest against a frozen candidate |

For each change record the affected and fixed commit IDs, regression test,
evidence location, reviewer, decision and date. Keep sensitive details in
the private reporting channel. Reopen entries when dependencies, key
derivation or the relevant platform assumptions change. A local passing
test establishes only its tested behavior.

## SDK review scope

For the desktop prototype use one independent random key per archive and
one writer per key. A failed write consumes its key. Never reuse that key
to retry encryption. The raw byte API has no global state. Backend callers
must enforce writer ownership, rate limits and authorization externally.
No production verification budget has been approved. See the
[adapter boundaries and test limits](sdk.md#desktop-workers).

Include bridge framing, subprocess boundaries, output publication, key
references and native credential providers in the independent review.
Explicitly retest on each target with an unavailable or locked service,
denied directory access, cancellation, a pre-existing destination and
process termination between key creation and publication. Record exact
service/backend versions and ACLs without exporting credentials.
