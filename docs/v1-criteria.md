# v1 acceptance criteria (Rust, format v0)

> **Status:** release gate for `1.0.0`.
> **Scope:** the Rust implementation of **format v0** only. v1 does not include
> format v2, encryption, compression, erasure coding or a GUI.
>
> Related: [roadmap.md](roadmap.md) · [format-v0.md](format-v0.md) ·
> [architecture.md](architecture.md) · [CONTRIBUTING.md](../CONTRIBUTING.md)

This document is the testable definition of "v1 is done". A criterion is either
**met** with linked evidence or **not met**; there is no partial credit. The
release checklist in [roadmap.md §14.7](roadmap.md#147-release-checklist) is a
subset of this gate.

---

### Evidence for the merged v0 implementation

- [Main CI at 8f146e3](https://github.com/RUdolf1517/shachofen/actions/runs/49079694716)
  passed all six platform/toolchain jobs and the Python oracle. The oracle
  checks move lists and game boundaries, both cross-decode directions and
  10,000 seeded legal lines. See [the reproduction guide](../tools/README.md).
- [Candidate checks for PR #1](https://github.com/RUdolf1517/shachofen/actions/runs/49078252942)
  tested the same source tree on Linux and macOS (x86-64 and ARM64) and
  Windows x86-64. All five unpacked executables passed the 11 golden cases
  and overwrite checks. These are development artifacts.
- [Additional CLI and rules tests](https://github.com/RUdolf1517/shachofen/actions/runs/49080035827)
  cover forced replacement, read-only symlink targets, invalid options and
  explicit positions for mate, stalemate, castling, en passant and promotion.
- [Extended compatibility](https://github.com/RUdolf1517/shachofen/actions/runs/49080014137/job/150972678740)
  passed on 10,000 random payloads, all legacy media and a 100 MiB SHA-256
  round trip (597.09 KiB/s encode and 3651.21 KiB/s decode on the runner).
- [Dependency audit](https://github.com/RUdolf1517/shachofen/actions/runs/49080014137/job/150972678749)
  passed cargo-audit and cargo-deny. The duplicate Windows package versions
  are documented in the [verification guide](../tools/README.md#dependency-checks).
- [Development measurements](architecture.md#development-measurements)
  cover 1 MiB runs.
- [Linux memory check at d92f267](https://github.com/RUdolf1517/shachofen/actions/runs/49137440773/job/151154436098)
  verified the 1 GiB zero-filled v0 round trip byte for byte. Encoder and
  decoder peak RSS were 4,308 and 4,504 KiB respectively, below 16 MiB.
  [Compatibility](https://github.com/RUdolf1517/shachofen/actions/runs/49137440773/job/151154436047)
  passed on the same revision. Six pgn and four decode shards passed.
  Two decode shards failed. Long fuzzing and release approval remain open.
  This evidence covers v0 only and must be repeated for a release candidate.

## 1. Scope and non-goals

### In scope

- `shachofen encode <input> <output>` — bytes → PGN, format v0.
- `shachofen decode <input> <output>` — PGN → bytes, format v0.
- Streaming I/O, bounded memory, stdin/stdout.
- Atomic output, overwrite protection, typed errors and exit codes.
- A single static binary for Linux, macOS and Windows.
- Compatibility with every PGN produced by the frozen Python reference.

### Out of scope for v1

- Format v2: AEAD, container header, arithmetic coding, Reed–Solomon, key
  management, random access by chunk.
- Compression, padding, metadata hiding.
- A GUI, a web service, cloud upload, or a PGN database.
- New features in the Python reference. `legacy/` is frozen.

v1 must not claim any security property it does not have. In particular, v1 is
**not encryption**: there is no key, no confidentiality and no integrity check.

---

## 2. Compatibility gate (must pass)

All criteria from [format-v0.md §7](format-v0.md#7-compatibility-criteria):

| ID | Criterion | Evidence |
|----|-----------|----------|
| C1 | `rust_decode(rust_encode(x)) == x` for every fixture and randomized input | property test + fixture suite |
| C2 | `python_decode(rust_encode(x)) == x` | differential harness |
| C3 | `rust_decode(python_encode(x)) == x` | differential harness |
| C4 | Rust and Python encoders produce the same game count and identical UCI move sequences per game | differential harness |
| C5 | Malformed input fails with a non-zero exit code, no panic and no partial output file | CLI error tests |
| C6 | Empty input and large inputs (≥ 100 MiB) behave correctly; the memory test uses 1 GiB | fixtures + 1 GiB test |

Additional must-pass cases:

- [x] Empty input → one zero-move game; decode → empty file (Q1).
- [x] Short inputs `00`, `ff`, `a5` and `00ff` match the test vectors in
      [format-v0.md Appendix A](format-v0.md#appendix-a--test-vectors-v0-python-chess-200).
- [x] The last move of the last game is truncated correctly; the final byte is
      exact.
- [x] Games ending by checkmate, stalemate, insufficient material, fifty-move
      rule and threefold repetition split at exactly the same points as Python.
- [x] Castling, promotion (all four pieces), en passant and underpromotion
      produce the same sorted UCI order as python-chess.
- [x] PGN text is not compared byte-for-byte; only game count and move
      sequences are compared.
- [x] The Python reference still decodes Rust output after a fresh clone with
      `chess==2.0.0`.

**Evidence required:** a CI job that runs the Python oracle against the Rust
binary in both directions and fails on any mismatch.

---

## 3. Functional requirements

- [x] Encoder reads the input incrementally; it does not load the whole file.
- [x] Decoder reads PGN game by game; it does not hold all games in memory.
- [ ] Decoder writes complete bytes as they accumulate and never emits partial
      output on failure. This remains open for stdout, which can contain a
      prefix on failure. File destinations have a separate atomicity check.
- [x] Output is written atomically: temp file in the destination directory,
      fsync, rename on success, cleanup on failure.
- [x] Existing output files are not overwritten without `--force`.
- [x] `-` works for stdin/stdout in both directions.
- [x] Progress and diagnostics go to stderr; stdout stays clean when output is
      `-`.
- [x] `--stats` prints games, moves, input bytes and output bytes to stderr.
- [x] `--quiet` suppresses non-error output.
- [x] Deterministic: the same input and version produce the same game count and
      move sequences.
- [x] Handles paths that are not valid UTF-8 on Unix.
- [x] Handles Windows atomic-rename and existing-file cases.
- [x] Rejects illegal PGN moves, truncated PGN and unreadable input with a
      typed error.
- [ ] No integer overflow on lengths or counts; use checked arithmetic where a
      value comes from input.
- [x] The full `legacy/test/` corpus round-trips, including the 40 MB GIF.

---

## 4. CLI contract

### Commands

```text
shachofen encode [OPTIONS] <INPUT> <OUTPUT>
shachofen decode [OPTIONS] <INPUT> <OUTPUT>
```

`inspect` is optional for v1 and is not a release blocker.

### Options

| Option | Applies to | Behaviour |
|--------|------------|-----------|
| `-f`, `--force` | encode, decode | overwrite an existing output |
| `-q`, `--quiet` | both | no progress or stats |
| `--stats` | both | print a summary to stderr |
| `--format v0` | both | explicit format; v0 is the only v1 value |
| `--version` | both | tool version, supported formats, git commit |
| `-h`, `--help` | both | full help with examples and exit codes |

### Exit codes

| Code | Meaning |
|-----:|---------|
| 0 | success |
| 1 | I/O error (open, read, write, rename) |
| 2 | usage error (bad flags, missing arguments) |
| 3 | invalid PGN or unsupported format |
| 4 | illegal move or rules error |

Codes `5`–`7` are reserved for v2 (authentication, unrecoverable corruption,
missing key). v1 must not use them.

### Behaviour

- [x] `--help` documents the format, the security limitation and every exit
      code.
- [x] `--version` reports `shachofen <semver>` plus `format v0`.
- [x] Unknown flags and missing arguments exit with code 2.
- [x] A failure never leaves a partial output file behind.
- [x] Overwriting is refused with a clear message unless `--force` is given.

---

## 5. Performance and resource gate

Reference machine: the development machine used for the baseline in
[architecture.md §5](architecture.md#5-measured-baseline). Results must be
recorded in the release notes or a benchmark document. **Throughput is measured
on payload bytes**: input bytes per second for encode, recovered bytes per second
for decode, not PGN bytes.

| Metric | Minimum for v1 | Stretch |
|--------|----------------|---------|
| Encode throughput | ≥ 150 KiB/s | ≥ 1 MiB/s |
| Decode throughput | ≥ 2 MiB/s | ≥ 5 MiB/s |
| Memory, 1 GiB input | < 32 MiB | < 16 MiB |
| Startup to first output | < 100 ms | < 50 ms |

On the reference machine, run `python tools/check_candidate.py BINARY --reference`
and `python tools/measure.py BINARY --mib 100 --reference`. Assess the median
of ten first-byte times for each action on the PNG fixture. Both medians
must be below 100 ms. Record maxima for diagnosis. Each invocation has
a 60-second deadline covering the output stream and process exit.
Throughput uses the full elapsed time per action for one verified 100 MiB
seeded random payload. Both minimum rates must hold.

The default JSON reports (`startup.json`, `throughput.json`) include binary
identity and runner details. Override the destination with `--report`.
Shared Actions runs and local runs without `--reference` report
`unassessed`. Only an explicit local reference assessment can pass or
fail these individual thresholds. Memory and other release criteria remain
separate.

Additional requirements:

- [ ] No full-file buffering in the codec (verified by a memory test).
- [x] Benchmarks are reproducible with a documented command.
- [x] The release build uses LTO and `codegen-units = 1`.
- [ ] Throughput does not collapse on inputs with many games or long games.

The Python baseline is ≈ 2.7 KiB/s encode and ≈ 12 KiB/s decode, so the minimum
is roughly a 55× encode and 170× decode improvement.

---

## 6. Quality, safety and security gate

- [x] No `unsafe` in our crates.
- [ ] No `unwrap`, `expect` or `panic!` reachable from input data. Invariant
      unwraps are commented and covered by tests.
- [ ] All user-facing failures are typed errors with a `Display` message.
- [x] `cargo clippy --all-targets -- -D warnings` is clean.
- [x] `cargo fmt --check` is clean.
- [x] MSRV is pinned in `rust-toolchain.toml` and tested in CI.
- [x] `cargo deny check` and `cargo audit` are clean, or every advisory is
      documented.
- [ ] Dependencies are minimal and licences are compatible with MIT.
- [ ] No path traversal, arbitrary overwrite or unsafe symlink handling.
- [ ] Resource limits: header lengths, game counts and move counts are
      sanity-checked before allocation.
- [ ] 24 hours of fuzzing the decoder and PGN parser without a crash.
- [x] The documentation states that v1 has no confidentiality or integrity.
- [ ] `SECURITY.md` lists v1 as supported and its scope.

---

## 7. Testing gate

- [x] Unit tests for bit order, chunk width, sorting and the final-chunk rule.
- [x] Golden fixtures with a SHA-256 manifest and recorded python-chess version.
- [ ] Differential tests C1–C6 in CI.
- [x] Property tests for arbitrary byte strings and random positions.
- [x] CLI integration tests: stdin/stdout, `--force`, `--quiet`, `--stats`,
      exit codes, atomic writes, Windows rename.
- [x] Corrupted/refusal cases: truncated PGN, illegal move, bad UTF-8 path,
      read-only output, missing input.
- [x] CI green on Linux, macOS and Windows, on stable and MSRV.
- [ ] Tests do not use the network or the clock and clean up temp directories.
- [x] The Python oracle job is reproducible from a fresh clone.

---

## 8. Documentation gate

Run `python3 tools/check_docs.py` for local links and heading anchors in the
root guides, docs tree and tools guide. Check release examples and links in
other packaged files separately against the candidate.

- [x] `README.md` explains what v1 is, how to install and run it, and links to
      the format and security limitations.
- [x] `docs/README.md` indexes every document.
- [x] `docs/format-v0.md` is normative and includes the test-vector appendix.
- [ ] `docs/architecture.md` reflects the shipped architecture and baseline.
- [x] `docs/roadmap.md` status is updated; completed milestones are marked.
- [ ] `docs/v1-criteria.md` (this file) is signed off.
- [ ] `SECURITY.md`, `CONTRIBUTING.md` and `CHANGELOG.md` are current.
- [ ] `shachofen --help` covers every command, option and exit code.
- [ ] Every documented example has been executed against the release binary.
- [ ] All relative links in Markdown resolve.
- [x] The Python reference is clearly marked as frozen and non-normative for
      new features.

---

## 9. Release gate

- [ ] Version is `1.0.0` in `Cargo.toml`; `Cargo.lock` is committed.
- [ ] `CHANGELOG.md` has a `1.0.0` entry.
- [ ] Signed git tag `v1.0.0`.
- [ ] Prebuilt binaries and SHA-256 checksums for Linux, macOS and Windows.
- [x] `legacy-v0` tag points at the frozen Python reference.
- [ ] `--version` matches the tag and reports format v0.
- [ ] Upgrade/downgrade test against the previous release (or the last RC).
- [ ] No open P0/P1 bugs; no known data-corruption or compatibility bug.
- [ ] `SECURITY.md` supported versions updated.
- [ ] Release notes link to the format spec, v1 criteria and known limitations.

---

## 10. Sign-off

| Role | Name | Date | Commit / tag |
|------|------|------|--------------|
| Maintainer | Rudolf1517 | | |
| Compatibility reviewer | | | |
| Release reviewer | | | |

A v1 release is approved only when every box above is checked and the
maintainer signs this table. Any unchecked item blocks `1.0.0`.
