# Documentation

Project documentation for **Shachofen** (Chess Encryption).

| Document | What it covers |
|----------|----------------|
| [roadmap.md](roadmap.md) | Detailed plan for rewriting the project in Rust: goals, architecture, milestones, testing, performance, risks, timeline, the full format v2 design (AEAD, header, arithmetic coding, erasure coding), and the versioning/release policy |
| [format-v0.md](format-v0.md) | Normative specification of the current bit format, including quirks and the compatibility contract |
| [architecture.md](architecture.md) | Audit of the original Python implementation, measured baseline and pain points |

## Project policies

| Document | What it covers |
|----------|----------------|
| [SECURITY.md](../SECURITY.md) | Supported versions, private vulnerability reporting, security scope, and what v0 does **not** protect |
| [CONTRIBUTING.md](../CONTRIBUTING.md) | Compatibility rules, development setup, pull-request requirements, code style, testing and review expectations |

## Reading order

1. **New contributor:** [architecture.md](architecture.md) → [format-v0.md](format-v0.md) → [roadmap.md](roadmap.md).
2. **Implementing the Rust port:** [format-v0.md](format-v0.md) first; it is the
   contract. Then follow the milestones in [roadmap.md](roadmap.md).
3. **Using the current tool:** see [`legacy/README.md`](../legacy/README.md).
4. **Contributing or reporting a vulnerability:** [CONTRIBUTING.md](../CONTRIBUTING.md)
   and [SECURITY.md](../SECURITY.md).

## Status

- **v0 (Python):** frozen, archived in [`legacy/`](../legacy), used as the
  compatibility oracle.
- **1.x (Rust):** planned. No Rust code exists yet; the roadmap is the source of
  truth for the rewrite.
- **2.x / format v2 (encrypted):** design only. AEAD, container header,
  arithmetic coding and erasure coding are specified in
  [roadmap.md §13](roadmap.md#13-format-v2--encrypted-authenticated-error-corrected-post-10).
  The full versioning policy is in
  [roadmap.md §14](roadmap.md#14-versioning-and-release-policy).
