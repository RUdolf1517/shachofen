# Current architecture audit (Python, v0)

This document records how the original implementation works, what it depends
on, and what we measured before starting the Rust rewrite. It is the factual
basis for [`roadmap.md`](roadmap.md) and [`format-v0.md`](format-v0.md).

Audited on 2026-12-07 against commit `7b84584` (the default branch, now `main`).

---

## 1. Repository layout (before the Rust rewrite)

```
.
├── cli.py            # argparse front-end: encode / decode
├── encode.py         # bytes -> PGN
├── decode.py         # PGN -> bytes
├── util.py           # bit formatting + PGN game splitting
├── requirements.txt  # `chess` (python-chess)
├── readme.md         # usage
├── LICENSE           # MIT
└── test/             # sample payloads (png, gif, mp3, txt)
```

After the restructuring, the Python implementation lives unchanged in
[`legacy/`](../legacy); `docs/` is the new home for design and planning.

---

## 2. Module responsibilities

| Module | Responsibility | Side effects |
|--------|----------------|--------------|
| `cli.py` | Argument parsing, existence checks, file read/write, user messages | prints, reads/writes files |
| `encode.py` | Read input bytes, drive the chess board, emit PGN string | reads input, prints progress |
| `decode.py` | Parse PGN games, replay moves, write decoded bytes | writes output, prints progress |
| `util.py` | `to_binary_string(num, bits)`, `get_pgn_games(pgn_string)` | none |

There is no package, no `__init__.py`, no tests and no type checking. The
modules are imported by relative name (`from util import ...`), so they only
work when the current directory is `legacy/`.

---

## 3. Data flow

### Encode

```
file bytes
   │  (read whole file, list[int])
   ▼
bit stream (MSB-first)
   │  chunk of k bits  ◄── k = min(floor(log2(L)), remaining_bits)
   ▼
legal moves (python-chess Board.generate_legal_moves)
   │  sorted by UCI string
   ▼
move index ──► Board.push_uci
   │
   ├─ game over? (≤1 legal move | insufficient material | claimable draw | EOF)
   │        └─ yes: pgn.Game().add_line(move_stack) → append string, reset board
   ▼
"\n\n".join(games) → output .pgn
```

### Decode

```
PGN text
   │  get_pgn_games(): pgn.read_game in a loop
   ▼
list[Game]
   │  for each game, fresh Board
   ▼
for each mainline move:
   legal moves sorted by UCI
   index = legal.index(move.uci())
   k = floor(log2(L))                       (normal move)
   k = min(floor(log2(L)), 8 - len(out)%8)  (last move of last game)
   out += zero_padded_binary(index, k)
   │
   ▼
every 8 bits → one output byte
```

---

## 4. External dependencies

| Dependency | Version used | Role | Rust replacement |
|------------|--------------|------|------------------|
| `python-chess` | 2.0.0 | move generation, legality, PGN parse/write, draw/material rules | `shakmaty` (+ `shakmaty::pgn` or `pgn-reader`) |
| Python stdlib | 3.15 | `argparse`, `io`, `math`, `time` | `clap`, `std::io`, integer math, `std::time` |

`requirements.txt` pins nothing (`chess`), so a fresh install can silently pick
a different python-chess version. This is a reproducibility risk for the
compatibility oracle; the Rust project must pin its chess crate and record the
oracle version in fixtures.

---

## 5. Measured baseline

Environment: macOS, Python 3.15, python-chess 2.0.0, single-threaded.

| Payload | Size | PGN size | Expansion | Games | Moves | Encode | Decode |
|---------|-----:|---------:|----------:|------:|------:|-------:|-------:|
| `test/test.txt` | 9 B | 189 B | 21.0× | 1 | 18 | < 0.01 s | < 0.01 s |
| `test/krabs.png` | 895 B | 12,231 B | 13.7× | 10 | 1,835 | 0.31 s | 0.08 s |
| `test/scream.mp3` | 87,072 B | 1,187,821 B | 13.6× | 1,103 | 176,636 | 31.15 s | 7.14 s |

Derived numbers:

- Encode throughput: **≈ 2.7 KiB/s** (≈ 5,700 moves/s).
- Decode throughput: **≈ 12 KiB/s** (≈ 24,700 moves/s).
- Average payload density: **≈ 3.94 bits per move**
  (87,072 B × 8 / 176,636 moves).
- Expansion is dominated by SAN move text (~6–8 bytes per move) plus one
  header block per game.

These numbers are the baseline for the performance targets in the roadmap.
Encoding is the bottleneck because every ply sorts and stringifies the full
legal-move list, and every game is kept in memory as text.

---

## 6. Correctness observations

Round-trip tests performed on 0, 1, 2, 3, 4, 8, 16, 64, 256 bytes and on the
sample files all succeeded: `decode(encode(x)) == x`.

Notable behaviours found while auditing:

1. **Empty input** produces one PGN game with no moves (`*`); decoding it
   yields an empty file. This is a consequence of quirk Q1 (`k == 0` emits no
   move), not an explicit special case.
2. **Game boundaries are part of the format.** The encoder resets the board
   after a terminal condition. If a Rust port ends games at different points,
   every subsequent position changes, the per-move bit widths change, and the
   payload is corrupted. The terminal predicate must match exactly.
3. **`can_claim_draw` means fifty-move rule or threefold repetition**, and is
   separate from `is_insufficient_material`. Both are used.
4. **The last move of the last game** is the only move whose bit width is
   truncated. This is how byte alignment is recovered on decode.
5. **No integrity data.** Any syntactically valid PGN decodes to bytes; there
   is no way to detect corruption.
6. **Sorting by UCI is essential.** The original code has a comment marking
   this as a fix; without it, encoding and decoding could disagree because
   `python-chess`'s internal move order is not a stable contract.
7. **No validation of decoded moves.** An illegal move raises a Python
   exception; there are no typed errors or exit codes.
8. **Progress output is unconditional**, which makes the functions unsuitable
   as a library API.

---

## 7. Pain points that motivate the rewrite

| Pain | Impact | Rust fix |
|------|--------|----------|
| Whole-file and whole-PGN buffering | Cannot process large files (the 40 MB sample would need > 500 MB PGN) | streaming reader/writer, bounded buffers |
| Per-move string allocation and sorting | ~2.7 KiB/s encode | sort compact move keys, reuse buffers |
| Runtime dependency on python-chess | install friction, version drift | single static binary |
| No error types / exit codes | scripts cannot distinguish failure modes | `thiserror`, documented exit codes |
| Prints inside library functions | unusable as a library | `tracing`/callback, CLI handles output |
| No test suite | refactors are unsafe | golden fixtures + differential + property tests |
| No format documentation | impossible to reimplement safely | `docs/format-v0.md` |

---

## 8. Behavioural surface to preserve

The Rust port must preserve, bit for bit:

- MSB-first bit order.
- Lexicographic UCI move ordering.
- `k = floor(log2(L))` and the final-chunk truncation rule.
- The exact game-ending predicate (≤1 legal move, insufficient material,
  fifty-move rule, threefold repetition, EOF).
- The `k == 0` no-move quirk (Q1).
- The PGN game count and move sequences.
- The empty-input behaviour.

Everything else — PGN headers, SAN formatting, progress messages, memory
layout, threading — is free to change.
