# Rust rewrite roadmap

> **Status:** planning · **Owner:** RUdolf1517 · **Last updated:** 2026-12-07
>
> Reference implementation: [`legacy/`](../legacy) (Python 3 + python-chess 2.0.0)
> Format specification: [`format-v0.md`](format-v0.md)
> Current-state audit: [`architecture.md`](architecture.md)

This is the step-by-step plan for replacing the Python implementation with a
Rust implementation that is **bit-for-bit compatible with format v0**, faster,
streaming, and packaged as a single binary.

The plan is written so that every milestone can be merged independently and the
Python implementation stays usable until the Rust one reaches parity.

---

## 1. Why rewrite

| Problem | Current state | Target |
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
- A general-purpose chess library. Chess rules are delegated to `shakmaty`.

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

```
.
├── Cargo.toml                  # workspace
├── Cargo.lock                  # committed (binary project)
├── rust-toolchain.toml         # pinned stable + components
├── rustfmt.toml
├── clippy.toml
├── README.md
├── LICENSE
├── docs/
│   ├── README.md
│   ├── architecture.md
│   ├── format-v0.md
│   └── roadmap.md
├── crates/
│   ├── shachofen-core/         # no CLI, no global state
│   │   ├── src/lib.rs
│   │   ├── src/bits.rs         # BitReader / BitWriter, MSB-first
│   │   ├── src/format.rs       # v0 constants + chunk-width math
│   │   ├── src/encode.rs       # Encoder
│   │   ├── src/decode.rs       # Decoder
│   │   ├── src/rules.rs        # Rules trait + shakmaty adapter
│   │   ├── src/pgn.rs          # PGN read/write adapter
│   │   └── src/error.rs
│   └── shachofen-cli/
│       └── src/main.rs         # clap front-end
├── tests/                      # workspace integration tests
│   └── fixtures/               # small golden files (checked in)
├── tools/
│   └── oracle.py               # Python oracle: generate fixtures, differential runs
└── legacy/                     # frozen Python implementation
```

Rationale:

- **`shachofen-core`** is pure and testable without files or a terminal. It
  exposes streaming functions over `Read`/`Write`.
- **`shachofen-cli`** owns argument parsing, progress, exit codes and atomic
  file replacement.
- **`tools/oracle.py`** imports the frozen `legacy/` modules and is the source
  of truth for compatibility. It is dev-only and never shipped.
- **`legacy/`** is kept as the reference implementation for at least one major
  release, and as the oracle for differential testing.

---

## 4. Public API design (core)

```rust
pub struct EncodeOptions {
    /// Reproduce v0 exactly (default). Reserved for future formats.
    pub format: Format,
    /// Optional progress callback, called once per completed game.
    pub progress: Option<Box<dyn FnMut(&Progress)>>,
}

pub struct DecodeOptions {
    pub format: Format,
    /// v0 strict mode: reproduce Python decoder quirks on arbitrary PGN.
    pub strict_v0: bool,
}

pub struct EncodeStats { pub games: u64, pub moves: u64, pub bytes_in: u64, pub bytes_out: u64 }
pub struct DecodeStats { pub games: u64, pub moves: u64, pub bytes_out: u64 }

pub fn encode<R: Read, W: Write>(
    input: R,
    output: W,
    opts: &EncodeOptions,
) -> Result<EncodeStats, Error>;

pub fn decode<R: Read, W: Write>(
    input: R,
    output: W,
    opts: &DecodeOptions,
) -> Result<DecodeStats, Error>;
```

Design rules:

- No printing inside the core. The CLI writes to stderr.
- No `unwrap`/`expect` on user input. Every failure becomes `Error`.
- Errors are typed (`thiserror`) and map to documented exit codes.
- The core is `#![forbid(unsafe_code)]` unless a benchmark proves it necessary.
- The writer must be buffered by the caller or internally (`BufWriter`).

---

## 5. Chess rules adapter

All chess logic goes through one small trait so it can be differentially tested
and, if needed, swapped:

```rust
pub trait Rules: Sized {
    fn start() -> Self;
    fn legal_moves_sorted(&self, out: &mut MoveList); // ascending UCI
    fn push_uci(&mut self, uci: &str) -> Result<(), Error>;
    fn is_terminal(&self) -> bool; // legal<=1 || insufficient || claimable draw
    fn history_pgn(&self) -> String;
}
```

Implementation notes:

- Use `shakmaty` for position, legal moves, UCI formatting, insufficient
  material, fifty-move rule and repetition detection.
- **Sort by UCI string ourselves.** Never rely on the library's move order.
  For speed, encode the sort key as `(from_square, to_square, promotion_rank)`
  because square indices are already `a1..h8` and promotion ASCII order is
  `b < n < q < r`; verify the key against a string sort in tests.
- `Move::Castle` must be serialized as king-from → king-to (`e1g1`, `e1c1`,
  `e8g8`, `e8c8`) to match python-chess.
- Repetition detection needs history. Use `shakmaty::PositionHistory` (or an
  equivalent zobrist-hash ring buffer) and verify threefold semantics against
  python-chess.
- **Do not trust** `is_insufficient_material` to be identical between libraries.
  python-chess uses a specific, non-obvious predicate (for example K+N vs K+N
  is **not** considered insufficient because the opponent's knight enables a
  selfmate). Port the predicate from `legacy/.venv/.../chess/__init__.py`
  (`Board.has_insufficient_material`) and property-test it against
  python-chess over random positions.
- Add a debug assertion that `legal_moves ≤ 218` and therefore `k ≤ 7`.

---

## 6. Streaming design

### 6.1 Encoder

The encoder never needs the file length up front:

1. Fill a small bit buffer from the input reader (e.g. 8 KiB chunks).
2. `k = min(floor(log2(L)), buffered_bits_remaining)`.
3. If the buffer is low and the reader is not at EOF, refill.
4. If EOF and `buffered_bits_remaining < k`, truncate `k` to the remaining
   bits; this is the final chunk.
5. Emit a PGN game whenever the terminal predicate fires or the payload ends.
6. Handle the zero-length input case by emitting one empty game, matching Q1.

Memory: one input chunk, one move list, one PGN game buffer, one output buffer.
No dependence on file size.

### 6.2 Decoder

The tricky part is that the **last move of the last game** is the only move with
a truncated width, and the decoder does not know a game is last until EOF.

Solution: stream game by game and **hold back the final move of each game**:

1. Parse one game.
2. Replay all moves except the last with `k = floor(log2(L))`, writing bits.
3. Keep the last move's index and `L` pending.
4. If another game follows, flush the pending move with `k = floor(log2(L))`.
5. At EOF, flush it with `k = min(floor(log2(L)), 8 - (bits_written % 8))`.
6. Flush complete bytes as they accumulate.

This yields O(1) state and byte-identical output to the Python decoder.

Use `pgn-reader` (streaming, low allocation) or `shakmaty::pgn`. Validate that
it accepts every PGN produced by python-chess, including games with zero moves
(`*`).

---

## 7. Milestones

Estimates assume one developer working part-time. Each milestone is a separate
branch merged into `master` after its acceptance criteria pass.

### M0 — Freeze the reference (0.5 day)

- [ ] Tag the Python state (e.g. `v0-python`) before deleting anything else.
- [ ] Pin the oracle dependency: create `tools/requirements-oracle.txt` with
      `chess==2.0.0`.
- [ ] Add `tools/oracle.py` with `encode`, `decode` and `compare` subcommands.
- [ ] Generate the initial fixture corpus (see §8).
- [ ] Record SHA-256 of every fixture and of its decoded output.

**Acceptance:** `python tools/oracle.py selftest` passes on the existing
`legacy/test/` samples and on 0/1/2/…-byte inputs.

### M1 — Workspace scaffolding (0.5 day)

- [ ] `cargo new --lib crates/shachofen-core`, `cargo new --bin crates/shachofen-cli`.
- [ ] Workspace `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`.
- [ ] `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` in CI.
- [ ] `README.md` updated: status, install, usage, links to `docs/`.
- [ ] `.gitignore` for `/target`, `*.pgn` outputs, `.venv`.

**Acceptance:** CI green on Linux, macOS and Windows; `cargo run -p
shachofen-cli -- --help` works.

### M2 — Bit primitives and format math (1 day)

- [ ] `BitReader` / `BitWriter` with MSB-first semantics, no allocation.
- [ ] `chunk_width(legal_moves: u32) -> u32` = integer `floor(log2)`.
- [ ] Unit tests for bit order, cross-byte reads, truncation, zero width.
- [ ] Property test: writing arbitrary `(value, width)` then reading returns
      the same value and advances the cursor correctly.

**Acceptance:** 100% branch coverage of `bits.rs`; no panics on malformed
widths.

### M3 — Rules adapter (2–3 days)

- [ ] `shakmaty` position wrapper, legal move enumeration, UCI serialization.
- [ ] Lexicographic UCI sort, including promotions and castling.
- [ ] `is_insufficient_material` ported/verified against python-chess.
- [ ] Fifty-move and threefold-repetition detection verified against
      python-chess.
- [ ] `is_terminal()` = `legal ≤ 1 || insufficient || claimable draw`.
- [ ] Differential test over ≥ 10,000 random games: for each position compare
      legal move set, sorted UCI list, terminal predicate.

**Acceptance:** zero divergences on the corpus. Any known, intentional
divergence is documented in `docs/format-v0.md` and excluded by an explicit
test.

### M4 — Encoder parity (2–3 days)

- [ ] Streaming encoder per §6.1.
- [ ] Emit one game per terminal condition; reset the board; join with blank
      line.
- [ ] Reproduce Q1 (zero-width move plays nothing) and empty-input behaviour.
- [ ] `EncodeStats`.
- [ ] Unit tests: 0, 1, 2, 3, 4, 7, 8, 9, 16, 255, 256 bytes; all-`0x00`,
      all-`0xFF`, random.

**Acceptance:** C4 holds against the Python encoder on all fixtures; C2 holds
for every fixture.

### M5 — Decoder parity (2–3 days)

- [ ] Streaming decoder per §6.2 with pending last move.
- [ ] Strict v0 mode reproducing Q2.
- [ ] Reject illegal moves, malformed PGN and truncated games with typed
      errors.
- [ ] Handle zero-move games.
- [ ] `DecodeStats`.

**Acceptance:** C1 and C3 hold on all fixtures, including the last-move
truncation cases; decoded SHA-256 matches the oracle.

### M6 — CLI (1–2 days)

- [ ] `shachofen encode <input> <output>` and `shachofen decode <input> <output>`.
- [ ] `-` for stdin/stdout; never mix progress into stdout when output is `-`.
- [ ] `--force` to overwrite, refuse by default.
- [ ] `--quiet`, `--stats`, `--strict-v0` (decode), `--format v0`.
- [ ] Atomic output: write to a temp file in the destination directory, fsync,
      rename on success; remove temp on failure.
- [ ] Exit codes: `0` ok, `1` I/O, `2` usage, `3` invalid PGN/format,
      `4` illegal move/rules.
- [ ] Progress on stderr only when it is a TTY.
- [ ] `inspect <file.pgn>` (optional but useful): games, moves, bits, estimated
      payload size.

**Acceptance:** CLI golden tests via `assert_cmd`; no partial files on error;
`--help` documents the format and exit codes.

### M7 — Verification suite (2–3 days)

- [ ] Checked-in fixture corpus (§8) with SHA-256 manifest.
- [ ] Differential harness: Python oracle ↔ Rust for every fixture in both
      directions.
- [ ] Property test: `rust_decode(rust_encode(x)) == x` for arbitrary `x`.
- [ ] Fuzz target `decode` (cargo-fuzz): no panic, only `Error`.
- [ ] Fuzz target `pgn` parser: no panic on arbitrary bytes.
- [ ] Cross-platform CI matrix.
- [ ] Optional: run the oracle on a nightly job.

**Acceptance:** ≥ 24 h fuzzing without a crash; all C1–C6 green.

### M8 — Performance (2–3 days)

- [ ] Criterion benchmarks: encode/decode for 1 KiB, 1 MiB, 10 MiB.
- [ ] Replace per-move `String`/`Vec<String>` with a fixed-capacity move list
      and compact sort keys.
- [ ] Reuse `Position`, move list and PGN buffer across plies.
- [ ] `BufWriter` with a ≥ 1 MiB buffer; avoid intermediate `String` for SAN
      unless writing PGN.
- [ ] Release profile: `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`
      for the CLI.
- [ ] Optional: parallel decode across games (each game decoded to a bit vector,
      concatenated in order, final trim applied once) — only if it does not
      compromise the streaming memory bound.
- [ ] Publish benchmark table in `docs/architecture.md`.

**Acceptance:** encode ≥ 150 KiB/s and decode ≥ 2 MiB/s on the reference
machine; memory < 32 MiB for a 1 GiB input (streaming).

### M9 — Release and decommission (1 day)

- [ ] Version `1.0.0`, `CHANGELOG.md`, signed tag.
- [ ] GitHub Releases with prebuilt binaries (Linux x86_64/aarch64, macOS
      x86_64/aarch64, Windows x86_64).
- [ ] `cargo install shachofen` works (if publishing to crates.io).
- [ ] `legacy/` stays for one release with a deprecation note; removal is a
      separate decision.
- [ ] Update `README.md`, `docs/README.md`, `docs/roadmap.md` status.

**Acceptance:** a user can download a binary and round-trip the sample corpus
without Python installed.

---

## 8. Test corpus

### 8.1 Checked-in fixtures (small)

| Fixture | Purpose |
|---------|---------|
| `empty.bin` | Q1, empty game |
| `one-byte-00.bin`, `one-byte-ff.bin` | minimal stream |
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

- Legal move generation and make-move: dominated by `shakmaty`.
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
| `shakmaty` draw/material semantics differ from python-chess | High | Corrupt game boundaries → C2/C3 fail | Port predicates explicitly; differential-test 10k+ positions; document divergences |
| PGN parser rejects valid python-chess output | Medium | C3 fails | Test against every fixture; fall back to `shakmaty::pgn`; add lenient mode |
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

---

## 12. Definition of done

- [ ] C1–C6 pass in CI on Linux, macOS and Windows.
- [ ] Differential harness green on the full fixture corpus and ≥ 10,000 random
      inputs.
- [ ] 24 h fuzzing without a crash.
- [ ] Benchmarks meet the M8 targets and are published.
- [ ] Memory stays bounded on a 1 GiB input.
- [ ] `shachofen --help` and `docs/` explain the format, CLI and exit codes.
- [ ] `legacy/` is frozen, tagged and documented as the reference.
- [ ] Release binaries available for the three major platforms.
- [ ] No `unwrap`/`expect`/`panic!` on user-controlled paths.
- [ ] `cargo clippy -- -D warnings` and `cargo fmt --check` are clean.

---

## 13. After 1.0 — format v2 (separate project)

v0 has no integrity check, no length field and no versioning. A future v2
container could add:

- magic + version header (`SCHF`, `u16` version);
- original length (`u64`) and CRC32C/xxHash of the payload;
- chunked games with per-chunk checksums, enabling random access and repair;
- explicit end-of-payload marker instead of the last-move truncation rule;
- optional compression before encoding;
- `decode` auto-detection of v0 vs v2.

v2 must be opt-in and must never change the behaviour of `--format v0`.
