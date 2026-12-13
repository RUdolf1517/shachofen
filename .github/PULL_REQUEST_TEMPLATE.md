## Summary

<!-- What changes, and why. Link the issue if there is one. -->

## Type of change

- [ ] Bug fix (no output change for valid input)
- [ ] Documentation
- [ ] CLI / UX (backward compatible)
- [ ] Performance
- [ ] Format v0 compatibility fix (must keep C1–C6 green)
- [ ] Format change (requires a new format version, not a v0 patch)
- [ ] Build / CI / dependencies
- [ ] Security fix (do not include exploit details in a public PR)

## Compatibility checklist

- [ ] C1–C6 are covered by tests and pass (see `docs/format-v0.md` §7).
- [ ] v0 output for existing fixtures is unchanged, or the change is
      explicitly a new format version.
- [ ] PGN text is not compared byte-for-byte; only game count and move
      sequences are.
- [ ] The Python oracle (`chess==2.0.0`) still decodes Rust output and
      vice versa.
- [ ] `docs/format-v0.md`, `docs/roadmap.md` and `CHANGELOG.md` are updated if
      behaviour changed.

## Quality checklist

- [ ] `cargo fmt --check` is clean.
- [ ] `cargo clippy --all-targets -- -D warnings` is clean.
- [ ] Default and all-feature workspace tests pass with locked dependencies.
- [ ] Draft changes include updated wire descriptions, vectors and migration notes.
- [ ] Documentation links pass `python3 tools/check_docs.py`.
- [ ] New behaviour has tests; corrupted/refusal cases are covered.
- [ ] No new `unsafe`; no reachable `unwrap`/`expect`/`panic!` on input data.
- [ ] Memory stays bounded; no full-file buffering in the codec.
- [ ] No new dependency without justification, licence check and `cargo deny`.

## Evidence

<!-- Commands run, benchmark numbers, or a short description of the manual
     checks. For compatibility changes, include the differential result. -->

## Notes for reviewers

<!-- Anything risky, intentionally deferred, or worth a second pair of eyes. -->
