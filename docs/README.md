# Documentation

Project documentation for **Shachofen** (Chess Encryption).

| Document | What it covers |
|----------|----------------|
| [roadmap.md](roadmap.md) | Detailed plan for rewriting the project in Rust: goals, architecture, milestones, testing, performance, risks, timeline |
| [format-v0.md](format-v0.md) | Normative specification of the current bit format, including quirks and the compatibility contract |
| [architecture.md](architecture.md) | Audit of the original Python implementation, measured baseline and pain points |

## Reading order

1. **New contributor:** [architecture.md](architecture.md) → [format-v0.md](format-v0.md) → [roadmap.md](roadmap.md).
2. **Implementing the Rust port:** [format-v0.md](format-v0.md) first; it is the
   contract. Then follow the milestones in [roadmap.md](roadmap.md).
3. **Using the current tool:** see [`legacy/README.md`](../legacy/README.md).

## Status

- **v0 (Python):** frozen, archived in [`legacy/`](../legacy), used as the
  compatibility oracle.
- **v1 (Rust):** planned. No Rust code exists yet; the roadmap is the source of
  truth for the rewrite.
