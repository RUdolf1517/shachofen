# Rust rewrite roadmap

> **Status:** v0 codec implemented, release validation in progress · **Owner:** RUdolf1517 · **Last updated:** 2026-12-13
>
> Reference implementation: [`legacy/`](../legacy) (Python 3 + python-chess 2.0.0)
> Wire specifications include [v0](format-v0.md), [draft container](format-v2.md), [draft carrier](carrier-v2.md)
> Current-state audit: [`architecture.md`](architecture.md)

This is the step-by-step plan for replacing the Python implementation with a
Rust implementation that is **bit-for-bit compatible with format v0**, faster,
streaming, and packaged as a single binary.

Sections 1–11 preserve the original rewrite plan and estimates. For current
implementation details see [architecture](architecture.md). Only the release
gates record acceptance.

---

## 1. Why rewrite

| Problem | Python baseline | Rust target |
|---------|---------------|--------|
| Encode speed | ≈ 2.7 KiB/s | ≥ 150 KiB/s at parity, ≥ 1 MiB/s optimized |
| Decode speed | ≈ 12 KiB/s | ≥ 2 MiB/s at parity, ≥ 5 MiB/s optimized |
| Memory | O(input + PGN + all games) | O(1) with respect to file size (streaming) |
| Distribution | Python + pip + python-chess | one static binary, no runtime |
| Errors | prints + tracebacks | typed errors + documented exit codes |
| Testing | none | golden + differential + property + fuzz |
| Documentation | one readme | `docs/` with normative format spec |

Non-goals for the Rust port:

- Changing the v0 bit format. v0 must decode forever.
- Adding encryption, compression or error correction to v0.
- A GUI, a web service, or cloud integration.
- A general-purpose chess library. The v0 engine uses `cozy-chess`.

---

## 2. Non-negotiable compatibility contract

The Rust port is accepted only when all of the following hold for the fixture
corpus and for randomized inputs:

- **C1** `rust_decode(rust_encode(x)) == x`
- **C2** `python_decode(rust_encode(x)) == x`
- **C3** `rust_decode(python_encode(x)) == x`
- **C4** `rust_encode(x)` and `python_encode(x)` have the same game count and
  identical move sequences per game.
- **C5** Malformed input produces a non-zero exit code and a human-readable
  error; no panics, no partial output files.
- **C6** Empty input (0 bytes) and large inputs (≥ 100 MiB) behave correctly.

**PGN text is not part of the contract.** The Rust writer may emit different
headers, move numbers or SAN formatting. Only the move sequence and game
boundaries matter.

Two implementation quirks are part of the contract and must be reproduced:

- **Q1** when the bit width for a ply is 0, no move is played (this is why an
  empty file becomes an empty game);
- **Q2** the decoder's handling of a zero-width move on arbitrary (non-encoder)
  PGN emits one `0` bit. This is unreachable from encoder output, but strict v0
  mode should reproduce it so that decoding arbitrary PGN matches Python.

---

## 3. Target repository layout

See the [repository overview](../README.md#repository-layout) and
[implementation map](architecture.md#rust-workspace). The frozen Python
tree and fixtures remain compatibility inputs.

## 4. Public API design (core)

The [v0 core](../crates/shachofen-core/src/lib.rs) exposes streaming
encode and decode operations over Rust I/O traits. CLI file policy stays
outside the core. The draft uses separate unpublished crates.

## 5. Chess rules adapter

The [rules adapter](../crates/shachofen-core/src/rules.rs) uses cozy-chess.
Check file-first square ordering, promotion suffixes, castling destinations,
material and prospective draw claims against the [oracle](../tools/README.md).
Library enumeration order cannot define a wire index.

## 6. Streaming design

See [implemented buffering and replay](architecture.md#rust-v0-development-implementation).
Preserve game boundaries, byte alignment and the final move through EOF.
The mainline parser rejects unsupported syntax. [v1 acceptance](v1-criteria.md)
requires memory evidence on a large stream.

---

## 7. Milestones

Development status (2026-12-13): checks below track implementation tasks.
Release approval still requires [the acceptance gate](v1-criteria.md).
The v0 engine uses MIT-licensed cozy-chess in place of the proposed GPL
dependency. The core accepts a borrowed progress callback. The bounded
mainline parser and parallel replay are described in [architecture.md](architecture.md).
The optional nightly oracle schedule remains deferred.


Estimates assume one developer working part-time. Each milestone is a separate
branch merged into `main` after its acceptance criteria pass.

### M0 — Freeze the reference (0.5 day)

- [x] Tag the Python state `legacy-v0` before deleting anything else.
- [x] Pin the oracle dependency: create `tools/requirements-oracle.txt` with
      `chess==2.0.0`.
- [x] Add `tools/oracle.py` with `encode`, `decode` and `compare` subcommands.
- [x] Generate the initial fixture corpus (see §8).
- [x] Record SHA-256 of every fixture and of its decoded output.

**Acceptance:** `python tools/oracle.py selftest` passes on the existing
`legacy/test/` samples and on 0/1/2/…-byte inputs.

### M1 — Workspace scaffolding (0.5 day)

- [x] `cargo new --lib crates/shachofen-core`, `cargo new --bin crates/shachofen-cli`.
- [x] Workspace `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`.
- [x] `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` in CI.
- [x] `README.md` updated: status, install, usage, links to `docs/`.
- [x] `.gitignore` for `/target`, `*.pgn` outputs, `.venv`.

**Acceptance:** CI green on Linux, macOS and Windows; `cargo run -p
shachofen-cli -- --help` works.

### M2 — Bit primitives and format math (1 day)

- [x] `BitReader` / `BitWriter` with MSB-first semantics, no allocation.
- [x] `chunk_width(legal_moves: u32) -> u32` = integer `floor(log2)`.
- [x] Unit tests for bit order, cross-byte reads, truncation, zero width.
- [x] Property test: writing arbitrary `(value, width)` then reading returns
      the same value and advances the cursor correctly.

**Acceptance:** 100% branch coverage of `bits.rs`; no panics on malformed
widths.

### M3 — Rules adapter (2–3 days)

- [x] `cozy-chess` position wrapper, legal move enumeration, UCI serialization.
- [x] Lexicographic UCI sort, including promotions and castling.
- [x] `is_insufficient_material` ported/verified against python-chess.
- [x] Fifty-move and threefold-repetition detection verified against
      python-chess.
- [x] `is_terminal()` = `legal ≤ 1 || insufficient || claimable draw`.
- [x] Differential test over ≥ 10,000 random games: for each position compare
      legal move set, sorted UCI list, terminal predicate.

**Acceptance:** zero divergences on the corpus. Any known, intentional
divergence is documented in `docs/format-v0.md` and excluded by an explicit
test.

### M4 — Encoder parity (2–3 days)

- [x] Streaming encoder per §6.1.
- [x] Emit one game per terminal condition; reset the board; join with blank
      line.
- [x] Reproduce Q1 (zero-width move plays nothing) and empty-input behaviour.
- [x] `EncodeStats`.
- [x] Unit tests: 0, 1, 2, 3, 4, 7, 8, 9, 16, 255, 256 bytes; all-`0x00`,
      all-`0xFF`, random.

**Acceptance:** C4 holds against the Python encoder on all fixtures; C2 holds
for every fixture.

### M5 — Decoder parity (2–3 days)

- [x] Streaming decoder per §6.2 with pending last move.
- [x] Strict v0 mode reproducing Q2.
- [x] Reject illegal moves, malformed PGN and truncated games with typed
      errors.
- [x] Handle zero-move games.
- [x] `DecodeStats`.

**Acceptance:** C1 and C3 hold on all fixtures, including the last-move
truncation cases; decoded SHA-256 matches the oracle.

### M6 — CLI (1–2 days)

- [x] `shachofen encode <input> <output>` and `shachofen decode <input> <output>`.
- [x] `-` for stdin/stdout; never mix progress into stdout when output is `-`.
- [x] `--force` to overwrite, refuse by default.
- [x] `--quiet`, `--stats`, `--strict-v0` (decode), `--format v0`.
- [x] Atomic output: write to a temp file in the destination directory, fsync,
      rename on success; remove temp on failure.
- [x] Exit codes: `0` ok, `1` I/O, `2` usage, `3` invalid PGN/format,
      `4` illegal move/rules.
- [x] Progress on stderr only when it is a TTY.
- [x] `inspect <file.pgn>` (optional but useful): games, moves, bits, estimated
      payload size.

**Acceptance:** CLI golden tests via `assert_cmd`; no partial files on error;
`--help` documents the format and exit codes.

### M7 — Verification suite (2–3 days)

- [x] Checked-in fixture corpus (§8) with SHA-256 manifest.
- [x] Differential harness: Python oracle ↔ Rust for every fixture in both
      directions.
- [x] Property test: `rust_decode(rust_encode(x)) == x` for arbitrary `x`.
- [x] Fuzz target `decode` (cargo-fuzz): no panic, only `Error`.
- [x] Fuzz target `pgn` parser: no panic on arbitrary bytes.
- [x] Cross-platform CI matrix.
- [ ] Optional: run the oracle on a nightly job.

**Acceptance:** ≥ 24 h fuzzing without a crash; all C1–C6 green.

### M8 — Performance (2–3 days)

- [x] Criterion benchmarks: encode/decode for 1 KiB, 1 MiB, 10 MiB.
- [x] Replace per-move `String`/`Vec<String>` with a fixed-capacity move list
      and compact sort keys.
- [x] Reuse board and PGN buffers with stack-allocated move storage.
- [x] `BufWriter` with a ≥ 1 MiB buffer; avoid intermediate `String` for SAN
      unless writing PGN.
- [x] Release profile: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`
      for the CLI.
- [x] Optional: parallel decode across games (each game decoded to a bit vector,
      concatenated in order, final trim applied once) — only if it does not
      compromise the streaming memory bound.
- [x] Publish benchmark table in `docs/architecture.md`.

**Acceptance:** encode ≥ 150 KiB/s and decode ≥ 2 MiB/s on the reference
machine; memory < 32 MiB for a 1 GiB input (streaming).

### M9 — Release and decommission (1 day)

- [ ] Version `1.0.0`, `CHANGELOG.md`, signed tag.
- [ ] GitHub Releases with prebuilt binaries (Linux x86_64/aarch64, macOS
      x86_64/aarch64, Windows x86_64).
- [ ] `cargo install shachofen` works (if publishing to crates.io).
- [ ] `legacy/` stays for one release with a deprecation note; removal is a
      separate decision.
- [x] Update `README.md`, `docs/README.md`, `docs/roadmap.md` status.

**Acceptance:** a user can download a binary and round-trip the sample corpus
without Python installed.

---

## 8. Test corpus

### 8.1 Checked-in fixtures (small)

| Fixture | Purpose |
|---------|---------|
| `empty.bin` | Q1, empty game |
| `one-byte-00.bin`, `one-byte-a5.bin`, `one-byte-ff.bin` | minimal stream |
| `two-bytes-crossing.bin` | chunk crossing a byte boundary |
| `three-bytes.bin` | odd trailing bits |
| `all-zero-64.bin`, `all-ff-64.bin` | long runs of 0/1 |
| `random-256.bin` | multiple games |
| `krabs.png` (895 B) | real image, 10 games |
| `test.txt` (9 B) | tiny text |
| `pgn/empty-game.pgn` | zero-move game |
| `pgn/multi-game.pgn` | several games |
| `pgn/castling-promotion.pgn` | UCI edge cases |
| `pgn/insufficient.pgn` | material rule |
| `pgn/fifty-move.pgn` | fifty-move rule |
| `pgn/threefold.pgn` | repetition rule |
| `pgn/illegal-move.pgn` | error path |
| `pgn/truncated.pgn` | error path |

For each payload fixture, store:

- the original bytes,
- the Python-encoded PGN,
- the SHA-256 of the decoded bytes,
- the Python/python-chess version.

Large samples (`scream.mp3`, `shrek.gif`, `spongebob.gif`) are **not** committed
again; `tools/oracle.py` regenerates them from `legacy/test/` on demand and
compares hashes.

### 8.2 Test layers

1. **Unit** — bit primitives, chunk math, sort keys.
2. **Golden** — encode fixtures, compare game count + move sequences; decode
   fixtures, compare bytes and SHA-256.
3. **Differential** — Python ↔ Rust in both directions.
4. **Property** — random byte strings round-trip; random positions produce the
   same legal-move ordering as python-chess.
5. **Fuzz** — decoder and PGN parser never panic.
6. **CLI** — exit codes, atomic writes, stdin/stdout, overwrite protection.
7. **Cross-platform** — Linux/macOS/Windows CI.

---

## 9. Performance plan

### 9.1 Targets

| Stage | Encode | Decode | Memory |
|-------|--------|--------|--------|
| Python baseline | 2.7 KiB/s | 12 KiB/s | O(file + PGN) |
| M4/M5 parity | ≥ 150 KiB/s (≈ 55×) | ≥ 2 MiB/s (≈ 170×) | O(1) |
| M8 optimized | ≥ 1 MiB/s (≈ 370×) | ≥ 5 MiB/s (≈ 420×) | < 32 MiB |

### 9.2 Where the time goes

- Legal move generation and make-move: dominated by `cozy-chess`.
- Sorting the move list: ~20–40 entries per ply.
- UCI string formatting: avoid in the hot path by comparing compact keys.
- PGN writing: SAN generation is expensive; only needed once per move for
  output, and cannot be avoided.
- Decoding: PGN parsing/SAN parsing dominates.

### 9.3 Optimizations, in order

1. Fixed-capacity move list (`SmallVec` or a custom `[Move; 256]`) and
   `sort_unstable_by_key`.
2. Compact sort key `(from, to, promotion)` instead of `String` allocation;
   verify against lexicographic UCI in tests.
3. Reuse `Position`/`PositionHistory` and buffers across plies.
4. `BufWriter` with a large buffer; write games incrementally.
5. Avoid `format!` in the hot loop; use `write!` into a reused buffer.
6. LTO + `codegen-units = 1`.
7. Parallel decode only if memory stays bounded; benchmark before merging.

---

## 10. Risks and mitigations

| Risk | Likelihood | Impact | Mitigation |
|------|-----------|--------|------------|
| `cozy-chess` draw/material semantics differ from python-chess | High | Corrupt game boundaries → C2/C3 fail | Port predicates explicitly; differential-test 10k+ positions; document divergences |
| PGN parser rejects valid python-chess output | Medium | C3 fails | Test against every fixture; review discrepancies against the supported PGN subset |
| UCI castling/promotion formatting differs | Medium | Move order mismatch | Explicit tests for all special moves; compare sorted lists |
| Threefold repetition history mismatch | Medium | Wrong game boundary | Use full position history, not just hash counters; compare on real games |
| Zero-width move quirk mishandled | Medium | Empty/forced inputs differ | Dedicated tests for Q1/Q2 |
| Streaming decoder mishandles last-move truncation | Medium | Last byte corrupted | Pending-last-move design; fixtures that end mid-chunk |
| Scope creep (v2 format, GUI) | Medium | Delays parity | Freeze v0 first; v2 in a separate milestone |
| Oracle version drift | Low | False failures | Pin `chess==2.0.0`; record version in fixtures |
| Windows path/atomic-rename differences | Low | CLI failures | CI on Windows; `tempfile` + `persist` |

---

## 11. Timeline (part-time, one developer)

| Week | Milestones | Outcome |
|------|-----------|---------|
| 1 | M0, M1, M2 | frozen oracle, workspace, bit primitives |
| 2 | M3 | rules adapter with parity tests |
| 3 | M4, M5 | encoder + decoder parity |
| 4 | M6, M7 | CLI, differential/fuzz suite |
| 5 | M8, M9 | performance, release |
| buffer | — | divergence fixes, docs |

Total: **≈ 4–5 weeks**. The critical path is M3 (rules parity); everything else
is mechanical once the rules adapter is trusted.

The opt-in v2 experiment proceeds alongside v0 validation.
The first stable release remains v0 only. See [v2 milestones](#1310-v2-milestones).

---

## 12. Definition of done

Use [v1 criteria](v1-criteria.md) for v0 and [v2 criteria](v2-criteria.md)
for the encrypted release. Milestone estimates do not certify either release.

---

## 13. Format v2 — encrypted, authenticated, error-corrected (post-1.0)

The feature `v2-draft` enables an unpublished CLI experiment. Default
builds expose v0. Only synthetic inputs are suitable for the draft.
The release number 2.0.0 and wire version 2 remain reserved.

### 13.1 Goals and non-goals

Recover the original bytes after bounded erasures and authenticate the
data before release. Preserve the v0 contract. No anonymity, freshness,
sender identity or random access to a compressed stream is promised.

### 13.2 Threat model

See [trust boundaries and exclusions](threat-model.md). A successful
repair can coexist with missing parity or altered games.

### 13.3 Container layout

[Format v2](format-v2.md) defines the draft wire bytes, length fields,
profile IDs, AAD and CRC rules. No optional length-hiding padding exists.
Compression operates on a single frame before splitting into records.

### 13.4 Encryption

See [design decisions](crypto-design.md), [key management](key-management.md)
and the [file key schedule](format-v2.md#file-key-and-counter).

### 13.5 Header and integrity

Inspection without credentials returns untrusted metadata. Data
authentication covers the global header. Parity and PGN formatting
remain outside that guarantee.

### 13.6 Segments

[Carrier framing](carrier-v2.md#segments-and-games) defines mandatory tags,
segment ordering, whitespace and board resets.

### 13.7 Arithmetic coding

The [integer model](carrier-v2.md#integer-model) defines the range coder.
See [measurements](benchmarks.md) for capacity and performance checks.

### 13.8 Error correction

[Recovery rules](format-v2.md#recovery) define group limits, slot positions,
padding and authentication after repair. The CLI uses eight data slots and
two parity slots by default, including for small inputs.

### 13.9 CLI and API

Use the [user guide](user-guide.md) for commands, format routing and
exit codes. The [binary API](format-v2.md#api-and-limits) and
[architecture](architecture.md) describe library boundaries.

### 13.10 v2 milestones

M0–M4 have [internal implementations](format-v2.md). M5 is in progress.
The [review guide](v2-review.md) describes the experimental CLI, verification
commands, deviations and remaining release gates. External review is pending.

| ID | Milestone | Deliverable | Estimate |
|----|-----------|-------------|---------:|
| V2-M0 | Spec + threat model | [wire specification](format-v2.md) and [threat model](threat-model.md), test vectors, wire-format review | 2 d |
| V2-M1 | Container + chunking | header, CRC32C, chunk table, v2 round-trip without crypto | 3–4 d |
| V2-M2 | AEAD + KDF | ChaCha20-Poly1305, optional AES-256-GCM, Argon2id, key handling, nonce tests | 3–4 d |
| V2-M3 | Arithmetic coder | uniform range coder, test vectors, capacity benchmark | 3–4 d |
| V2-M4 | Erasure coding | RS groups, parity chunks, recovery and failure tests | 3–4 d |
| V2-M5 | Hardening + release | fuzzing, tamper tests, external crypto review, docs, release | 1–2 wk |

Total: **≈ 4–6 weeks** plus the external review. The format must not ship as
"stable" before that review.

### 13.11 Security acceptance tests

Track evidence against [v2 acceptance criteria](v2-criteria.md). The
[review brief](crypto-audit.md) defines the external assessment.

### 13.12 Compatibility and migration

Follow the [compatibility table](user-guide.md#compatibility-and-migration).
Retired drafts have no automatic upgrade path. Preserve the original reader.

### 13.13 Known limitations

See [resource limits](v2-review.md#bounds-and-residual-risk) and
[residual risks](threat-model.md). Revisit limits, key usage and supported
platforms before assigning a stable wire identifier.

---

## 14. Versioning and release policy

> There are **two independent version axes**: the wire format and the tool
> release. Do not mix them. The project also uses generation labels informally,
> but they are never a substitute for either axis.

### 14.1 Terms

| Term | Values | Meaning |
|------|--------|---------|
| **Format version** | `v0`, `v2`, `v3`, … | the bitstream / container format; a single integer |
| **Release version** | `0.x.y`, `1.x.y`, `2.x.y` | SemVer of the binary, CLI and library API |
| **Generation** (informal) | gen 0, gen 1, gen 2 | documentation shorthand only |

Mapping:

| Generation | Implementation | Format(s) | Release line |
|-----------:|----------------|-----------|--------------|
| 0 | Python reference in `legacy/` | v0 | tag `legacy-v0` (no SemVer) |
| 1 | Rust rewrite | v0 | `1.x.y` |
| 2 | Rust + encrypted format | v0 and v2 | `2.x.y` |

**There is no format v1.** The Rust rewrite is a new *implementation* of format
v0; it does not change the bitstream, so it does not get a format version. The
next format after v0 is v2, which keeps the format number aligned with the
generation that introduces it. "v1" in prose always means the first Rust
generation, never a wire format.

### 14.2 Format version rules

- Format versions are integers, assigned only when the wire format changes.
  There is no `format v2.1`; a change to v2 becomes `format v3`.
- **v0 is frozen** at the `legacy-v0` tag. It is decoded forever and is never
  modified. A bug fix that changes v0 output requires a new format, not a patch.
- **v2 is frozen at release `2.0.0`** (after milestone V2-M5). Before that,
  M1 through M5 use unpublished draft IDs.
- A tool release may support several formats; the support matrix is in §14.5.
- The draft defaults to v0. Explicit v2 and auto read marked draft input
  only. A missing marker fails in those modes. With explicit or default v0,
  stripped markers cannot reliably be detected. Inspection without a key
  provides no authentication.

### 14.3 Release version rules (SemVer)

**MAJOR** — breaking change:

- changing the v0 bitstream, move ordering, game-splitting predicate or
  last-move rule;
- changing the default encode format;
- removing a CLI flag or changing its meaning, exit codes or stdio behaviour;
- changing library API signatures or semantics;
- introducing a new format generation (even if it is opt-in), because it adds a
  new compatibility surface and new dependencies;
- changing a failure mode from fail-closed to fail-open.

**MINOR** — backward-compatible:

- new CLI flags or library functions;
- performance improvements;
- new diagnostics, `inspect` fields or documentation;
- dependency upgrades that do not change output;
- an MSRV increase (announced; see §14.6).

**PATCH** — fixes only:

- bug fixes that do not intentionally change valid output;
- security fixes;
- documentation and metadata fixes.

Pre-1.0 (`0.x.y`) is the Rust preview line: format v0 only, no stability
promise, and breaking changes may happen in any `0.x` release. `1.0.0` is the
first stable Rust release and supports format v0 only. `2.0.0` adds format v2
as an opt-in format; v0 remains the default and remains fully supported.
`3.0.0` is reserved for format v3 or another breaking change.

A new format generation is deliberately a **MAJOR** release even when it is
opt-in. This keeps the tool major version and the format generation aligned and
makes the support boundary obvious to users.

### 14.4 Release order, tags and artifacts

1. Tag `legacy-v0` — freeze the Python reference and its fixtures.
2. `1.0.0-rc.N` → `1.0.0` — stable Rust, format v0 only.
3. `2.0.0-rc.N` → `2.0.0` — format v2 opt-in, v2 wire format frozen.
4. `3.0.0` — future format v3 or breaking change.

Rules:

- Git tags are `vX.Y.Z` (for example `v1.0.0`, `v2.0.0-rc.1`) and are signed.
- `--version` prints the tool version, the supported formats and the git commit.
- `CHANGELOG.md` follows *Keep a Changelog*; every release has notes and
  checksums for the binaries.
- The tool version is **not** embedded in the PGN. Only the format version is
  authoritative. A PGN tag may carry a tool hint, but it is never trusted.

### 14.5 Compatibility matrix

These are release targets. For development builds see the [current matrix](user-guide.md#compatibility-and-migration).

| Tool | format v0 | format v2 |
|------|:---------:|:---------:|
| Frozen Python (`legacy/`) | encode + decode | not supported |
| Rust 1.x | encode + decode | not supported; detects the marker and refuses |
| Rust 2.x | encode + decode | encode + decode |

Rules:

- A v0 PGN produced by any v0-capable tool decodes in any other v0-capable tool
  (C1–C4 in §2).
- Rust 1.x detects the `[Shachofen "2"]` marker and refuses a v2 PGN. If the
  marker is stripped, a v2 PGN is indistinguishable from v0 and may decode to
  garbage; this is documented, not a supported path.
- Frozen Python has no v2 awareness at all. Feeding it a v2 PGN makes it attempt a
  v0 decode and produce garbage. This is a documented limitation; do not do it.
- Rust 2.x decodes both formats. `--format v2` on a v0 PGN is an error, not a
  fallback.
- v0 remains the default encode format. v2 requires an explicit `--format v2`
  and a key; it is never selected implicitly for encoding.

### 14.6 Deprecation and support

- CLI flags are deprecated in a MINOR release with a warning and removed in the
  next MAJOR. They are never removed silently.
- Format v0 **decode is never removed**, regardless of the tool version.
- The Python reference is frozen. It receives no new features; a critical
  security fix is applied only if it does not change v0 output, otherwise the
  limitation is documented and the fix lands in Rust.
- MSRV may increase in a MINOR release. It is pinned in `rust-toolchain.toml`
  and announced in the changelog; it is not treated as a breaking change.
- Security support follows [`SECURITY.md`](../SECURITY.md): the latest release
  and `main`.
- Dependency security patches ship in PATCH releases; major dependency upgrades
  ship in MINOR or MAJOR releases with a compatibility test run.

### 14.7 Release checklist

- [ ] `Cargo.toml` version bumped; `Cargo.lock` committed.
- [ ] `CHANGELOG.md` entry written.
- [ ] `--version` reports the correct tool version and format list.
- [ ] v0 compatibility suite passes (C1–C6).
- [ ] v2 suite passes, if this is a 2.x release.
- [ ] `docs/README.md` status and this roadmap are updated.
- [ ] `SECURITY.md` supported versions are updated.
- [ ] Tag is signed; release notes and binary checksums are published.
- [ ] Upgrade and downgrade behaviour is tested against the previous release.
