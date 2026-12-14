# Shachofen documentation

The default development CLI handles **v0**. Anyone can recover its contents.
The optional **v2-draft** CLI is for synthetic data only. Stable format 2
is reserved. No stable release or independent cryptographic approval is claimed.

| Task | Start here |
|---|---|
| Track remaining work before a stable release | [2.0.0-alfa](remaining-2.0.0-alfa.md) |
| Try encrypted bytes from Rust, Python or Node.js (synthetic only) | [SDK examples](sdk.md) |
| Install, convert files, diagnose errors or migrate | [User guide](user-guide.md) · [Quick start](quick-start.md) |
| Implement a compatible reader | [v0](format-v0.md) · [Draft container](format-v2.md) · [Draft chess carrier](carrier-v2.md) |
| Understand implementation and plans | [Architecture](architecture.md) · [Roadmap](roadmap.md) · [Changelog](../CHANGELOG.md) |
| Assess protection and limitations | [Threat model](threat-model.md) · [Design decisions](crypto-design.md) · [Key handling](key-management.md) |
| Reproduce checks | [v0 oracle](../tools/README.md) · [Vectors](test-vectors.md) · [Fuzzing](fuzzing.md) · [Benchmarks](benchmarks.md) |
| Review v2 | [CLI review](v2-review.md) · [External brief](crypto-audit.md) · [Historical internal report](crypto-audit-internal.md) · [Findings](findings.md) · [Local security checks](security-evidence.md) |
| Evaluate a release | [v1 criteria](v1-criteria.md) · [v2 criteria](v2-criteria.md) · [Release procedure](release-process.md) |
| Contribute or report a security issue | [Contributing](../CONTRIBUTING.md) · [Private reporting](../SECURITY.md) |

## Which document governs?

The wire specifications define bytes and chess moves. The carrier and
container specifications apply together for the indicated draft IDs.
The user guide describes CLI policy. The roadmap tracks plans and versioning.
Release gates require evidence for the exact candidate. A discrepancy with
code or vectors should be investigated and recorded before release.

The frozen [Python reference](../legacy) at `legacy-v0` is the v0 oracle.
Rust 1.x targets the same format. There is no wire format 1.
