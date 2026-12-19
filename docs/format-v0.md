# Format v0 — normative specification

This document describes the on-the-wire format produced by the original Python
implementation in [`legacy/`](../legacy). It is the **compatibility contract**
for the Rust rewrite: a Rust encoder must produce PGN whose move sequences are
identical to the Python encoder, and a Rust decoder must turn any such PGN back
into the exact original bytes.

The format is a **steganographic encoding**, not encryption. There is no key,
no authentication and no integrity check.

- Reference implementation: `legacy/encode.py`, `legacy/decode.py`, `legacy/util.py`
- Reference chess library: `python-chess` 2.0.0
- Container: ordinary PGN, one or more standard chess games
- Payload alphabet: arbitrary bytes
Each game adds a header and result even when the payload is tiny. Move
text varies with the positions reached and the number of games. These
[fixtures](../tests/fixtures/manifest.json) and [measurements](benchmarks.md)
illustrate the range. They establish no upper bound.

| Payload | Input bytes | PGN bytes | Expansion |
|---|---:|---:|---:|
| Empty | 0 | 94 | Undefined |
| Single byte 0x00 | 1 | 103 | 103× |
| Single byte 0xFF | 1 | 104 | 104× |
| PNG fixture | 895 | 12,231 | 13.7× |
| Seeded random | 1,024 | 14,078 | 13.7× |
| All zeros | 1,024 | 26,194 | 25.6× |

---

## 1. Bit stream

The input file is a sequence of bytes. It is consumed as a sequence of bits in
**most-significant-bit-first** order:

```
byte 0xB5 = 1011 0101  ->  bits: 1,0,1,1,0,1,0,1
```

The stream has exactly `8 × file_size` bits. There is no header, no length
field, no magic number and no checksum.

---

## 2. Move alphabet

At every ply the encoder enumerates the legal moves of the current position and
sorts them by their **UCI string in ascending ASCII (lexicographic) order**.

For a position with `L` legal moves, the number of bits carried by one move is:

```
k = floor(log2(L))
```

Consequently a move encodes an integer in `[0, 2^k)`, written as exactly `k`
bits, most-significant bit first. Only the first `2^k` moves of the sorted list
are reachable; the remaining `L - 2^k` moves are never selected.

Examples:

| `L` | `k` | usable moves | bits per move |
|----:|----:|-------------:|--------------:|
| 20  | 4   | 16           | 4             |
| 30  | 4   | 16           | 4             |
| 31  | 4   | 16           | 4             |
| 32  | 5   | 32           | 5             |
| 218 | 7   | 128          | 7             |

`L ≤ 218` for standard chess, so `k ≤ 7`. This bound is relied upon by the
look-ahead in the reference encoder.

UCI ordering is raw string ordering, which for square names equals
file-then-rank order (`a1 < a2 < … < a8 < b1 < … < h8`). Promotion suffixes
sort as ASCII: `b < n < q < r` (e.g. `e7e8b < e7e8n < e7e8q < e7e8r`).
Castling is written in standard UCI as king-from → king-to (`e1g1`, `e1c1`,
`e8g8`, `e8c8`).

---

## 3. Encoding algorithm

```
bits   := msb_first_bits(file_bytes)
i      := 0
board  := initial_position
games  := []

while true:
    moves := sort_by_uci(legal_moves(board))
    L     := len(moves)
    k     := min(floor(log2(L)), len(bits) - i)

    # Quirk Q1: when k == 0 no move is emitted at all.
    if k > 0:
        idx := integer_value(bits[i .. i+k])      # MSB-first
        board.push(moves[idx])
        i += k
    # when k == 0, i does not advance and no move is played

    if L_after(board) <= 1
       or is_insufficient_material(board)
       or can_claim_draw(board)
       or i >= len(bits):
        games.append(to_pgn(board.history))
        board := initial_position

    if i >= len(bits):
        break

output := join(games, "\n\n")
```

Notes:

- `L_after(board)` is the legal-move count **after** the pushed move.
- `can_claim_draw` is python-chess's predicate: **fifty-move rule or threefold
  repetition**. It does *not* include insufficient material; that is a separate
  check in the condition above.
- The game-ending test runs after the move, so a game may end because the
  opponent has zero or one legal move (checkmate, stalemate, or a forced move),
  because of insufficient material, because of a claimable draw, or because the
  payload is exhausted.
- The board is reset for every game. Games are independent apart from the
  shared bit stream.
- The final chunk is truncated to the number of remaining bits. Therefore the
  encoded stream always ends exactly on a byte boundary.
- An empty input file yields one PGN game with zero moves (`*`). See Q1.

---

## 4. Decoding algorithm

For streams produced by the v0 encoder, the recovered bit count is a
multiple of eight. The following pseudocode assumes such a stream.

```
games   := parse_pgn(pgn_text)
out     := []            # bits
for gi, game in enumerate(games):
    board := initial_position
    moves := mainline(game)
    for mi, move in enumerate(moves):
        legal := sort_by_uci(legal_moves(board))
        L     := len(legal)
        idx   := index_of(move, legal)

        if gi == last_game and mi == last_move:
            k := min(floor(log2(L)), 8 - (len(out) mod 8))
        else:
            k := floor(log2(L))

        out.append(msb_bits(idx, k))     # zero-padded to k
        board.push(move)

assert len(out) mod 8 == 0
write_bytes(out, msb_first)
```

Notes:

- The special case for the last move of the last game reconstructs the
  truncated final chunk. Without it, the trailing padding bits would be
  interpreted as data.
- The decoder never consults the encoder's terminal predicate; game boundaries
  are taken from the PGN itself.

### Inputs outside the encoder contract

The frozen Python decoder looks up each parsed mainline move in the sorted
legal moves. The Python PGN parser can recover a prefix after a parse error.
The decoder does not check the parser's error list. Both Rust modes check
move legality and apply the Rust parser's limits.

| Decoder | End of an unaligned stream | Result for `1. a3 *` (four bits) |
|---|---|---|
| Frozen Python | Flush only when a whole move ends on a byte boundary. Drop the entire remaining block, including any complete bytes in it. | Success, zero bytes |
| Default Rust | Emit complete bytes as they become available. Reject an incomplete final byte or an index outside the allowed width. | Exit 3, zero bytes |
| Rust `--strict-v0` | Follow the Python flush rule and preserve at least one bit per move. Reject an unaligned pending buffer exceeding 1 MiB of complete bytes. | Exit 0, zero bytes |

---

## 5. Worked example

For a 1-byte file `0xA5 = 1010 0101`:

1. Start position, `L = 20`, `k = min(4, 8) = 4`.
2. Chunk `1010` = 10 → sorted move #10 (0-based) is played.
3. `k = min(4, 4) = 4`; chunk `0101` = 5 → sorted move #5 is played.
4. Payload exhausted → emit the game, stop.

The decoder replays the two moves, computes `k = 4` for the first and
`k = min(4, 8 - 4) = 4` for the last, and recovers `1010 0101 = 0xA5`.

---

## 6. Quirks and latent bugs in v0

These are behaviours of the reference implementation that the Rust port must
either reproduce or deliberately document as a divergence.

| ID | Behaviour | Reachable from encoder? | Rust decision |
|----|-----------|------------------------|---------------|
| Q1 | `to_binary_string(0, 0)` returns `"0"`, so when `k == 0` the move table is empty and **no move is played**; an empty file produces an empty game. | Yes (empty input; `k == 0` otherwise implies EOF) | Reproduce exactly. |
| Q2 | Decoder builds `bin(index)[2:]`, which is `"0"` for index 0, then pads to `k`; for `k == 0` it emits **one** spurious bit. | No (encoder never encodes a move from a one-legal-move position) | Reproduce in strict v0 mode within the documented parser and buffer limits. |
| Q3 | Encoder holds the whole input file and all PGN games in memory. | Yes | Do **not** reproduce; stream in Rust. |
| Q4 | Decoder loads all games before writing. | Yes | Do **not** reproduce; stream game-by-game. |
| Q5 | No length/checksum: a corrupted or unrelated PGN silently decodes to garbage. | Yes | Preserve v0. Encrypted drafts use a separate container. |
| Q6 | `int(log2(L))` uses floating point. | Yes | Use integer `floor(log2)`; `L ≤ 218` makes this exact. |
| Q7 | Encoder looks ahead at most 2 bytes (`k + offset ≤ 14`). | Yes | Keep an equivalent bounded bit window, with a debug assertion. |
| Q8 | Game splitting depends on python-chess's exact `is_insufficient_material` and `can_claim_draw` semantics. | Yes | Must be parity-tested against python-chess. |
| Q9 | PGN text is python-chess's default output (headers, SAN, formatting). | Yes | PGN text need **not** be byte-identical; move sequences must be. |
| Q10 | Decoder does not verify that the number of games matches the payload. Extra games produce extra bits. | Yes | Keep v0 behaviour; optionally warn. |

---

## 7. Compatibility criteria

A Rust implementation is v0-compatible if and only if all of the following hold
for the fixture corpus and for every byte string `x`:

1. `rust_decode(rust_encode(x)) == x`
2. `python_decode(rust_encode(x)) == x`
3. `rust_decode(python_encode(x)) == x`
4. `rust_encode(x)` and `python_encode(x)` contain the same number of games, and
   each game contains the same sequence of moves.

Operational criteria, checked through the CLI:

5. Malformed input produces a non-zero exit code and a human-readable error;
   there are no panics and no partial output files.
6. Empty input (0 bytes) and large inputs (≥ 100 MiB) behave correctly.

Textual PGN equality is explicitly **not** required: different PGN writers
produce different headers, comments, move numbers and SAN formatting.

---

## Appendix A — Test vectors (v0, python-chess 2.0.0)

These vectors were produced by the frozen Python reference in `legacy/` with
`chess==2.0.0`. They are regression anchors for the Rust port.

**Normative part:** the input bytes and the move sequences. A compatible
encoder must produce the same number of games and the same move sequence for
each game. The PGN SHA-256 values cover the exact Python output, including
default headers, and are **not** a requirement for the Rust writer.

| Input (hex) | Games | Moves | Move sequences (UCI) | PGN bytes | PGN SHA-256 | Decoded SHA-256 |
|-------------|------:|------:|----------------------|----------:|-------------|-----------------|
| *(empty)* | 1 | 0 | *(no moves)* | 94 | `e41757e80a9525859a1d0b85a486678ea6c7ee1579fc71424f54f3ab873f7f1c` | `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| `00` | 1 | 2 | `a2a3 a7a5` | 103 | `05dbdc42e48bef7267056d490e12858149ba47e2bbce60a3697cb969092a5cf6` | `6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d` |
| `ff` | 1 | 2 | `g1h3 g7g6` | 104 | `4f709f75f80f6dea98facc024f99bbd5002028fc8ec6781d4be46557bb3b5984` | `a8100ae6aa1940d0b663bb31cd466142ebbdbd5187131b92d93818987832eb89` |
| `a5` | 1 | 2 | `e2e3 b8c6` | 104 | `13e1348c5dd05005d19538da0917af97a3d5375472090d498ddf8b0df02f2a4b` | `6922e93e3827642ce4b883c756b31abf80036649d3614bf5fcb3adda43b8ea32` |
| `00ff` | 1 | 4 | `a2a3 a7a5 g2g3 g7g5` | 112 | `93a311747aa3b648edcf963aa816a63f1e70fae0e4ff721d5a6629d13ecdc65b` | `06eb7d6a69ee19e5fbdf749018d3d2abfa04bcbd1365db312eb86dc7169389b8` |

Notes:

- The empty input is the Q1 case: one game with zero moves (`*`), and decoding
  it produces an empty file.
- The `a5` vector is the worked example from §5: `1010 0101` → `e2e3 b8c6`.
- The decoded SHA-256 of each vector equals the SHA-256 of the input bytes.

To regenerate the vectors, run the library directly (the CLI writes PGN with the
platform default newline, so use the library to get the hashes above):

```sh
cd legacy
python3 -m venv ../.venv
../.venv/bin/pip install 'chess==2.0.0'
../.venv/bin/python - <<'PY'
import hashlib, pathlib, tempfile
from encode import encode
from decode import decode

for hex_input in ["", "00", "ff", "a5", "00ff"]:
    data = bytes.fromhex(hex_input)
    with tempfile.TemporaryDirectory() as d:
        src = pathlib.Path(d, "in.bin")
        dst = pathlib.Path(d, "out.bin")
        src.write_bytes(data)
        text = encode(str(src))
        decode(text, str(dst))
        assert dst.read_bytes() == data
        print(hex_input or "(empty)", len(text.encode()),
              hashlib.sha256(text.encode()).hexdigest())
PY
```
