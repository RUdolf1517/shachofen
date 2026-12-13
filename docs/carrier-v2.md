# V2-M3 experimental chess carrier

The unpublished `shachofen-carrier` crate maps a nonempty binary segment to
standard-start chess games. The default CLI excludes it. The optional CLI uses it for [0x87–0x8A](format-v2.md). It adds no integrity
or secrecy. Always validate the recovered container with the appropriate
profile. The draft is deliberately strict about tags, line endings and SAN.

## Integer model

Start with the inclusive interval [0, 2^64 − 1]. Read the segment as big-endian
bytes followed by infinite 0x55 padding. The first eight bytes form the code.
Use the same legal UCI ordering and terminal rules as the v0 encoder. For each
nonterminal position with L legal moves, let W = high − low + 1 and define

```text
cut(i) = low + floor(W * i / L)
rank   = floor(((code - low + 1) * L - 1) / W)
```

Play that zero-based rank. Both directions replace the interval with
[cut(rank), cut(rank + 1) − 1]. Width and products use u128 intermediates.
The decoder obtains ranks from the actual moves and needs no input code.

Normalize repeatedly after each move, stopping when the expected byte count
has been emitted.

1. If both top bytes agree, emit that byte, then any pending bytes. Drop the
   top byte of each endpoint and of the code. Append 00 to low, FF to high
   and the next input byte to the code.
2. Otherwise, when W ≤ 2^48, the interval straddles a single top-byte
   boundary. The second bytes of low and high must be FF and 00 respectively.
   Remember the lower top byte, defer one byte, drop the second byte instead
   of the first and append as above. Repeated deferrals retain the same
   boundary. When step 1 resolves the side, each deferred byte is FF for the
   lower side and 00 for the upper side.
3. Otherwise continue with the next move.

The terminal interval must contain 0x5555555555555555. Deferred bytes cannot
extend into padding because neither FF nor 00 equals 55. Reject overrun,
premature game ends, missing games, extra moves or a noncanonical suffix.

## Segments and games

Use segment 0 for the 64-byte container header and i+1 for record i. Each
segment begins from a fresh board and interval. A game ending inside a
segment resets the board only. No game spans multiple segments. The caller
provides the expected segment number and length (1 through 1048632 bytes).
A data record occupies 20 bytes plus its expected payload length and,
for encrypted profiles, a 16-byte tag. A parity record occupies the configured
chunk size plus 56 bytes. See the [layout](format-v2.md#layout).

Each game has exactly four tags in order, Shachofen "2", Segment (decimal),
Seq (decimal game index starting at zero within the segment), Result "*".
Use LF, a blank line after the tags and a blank line after the movetext.
Write a move number before every white move and use canonical SAN. Terminate
with *. The decoder accepts ASCII whitespace between tokens. No comments,
variations, CRLF conversion or arbitrary PGN editing are supported.

Use decode_prefix for concatenated segments and check that the final remainder
is empty. decode does this check for one segment. The caller owns the PGN
string and must limit its size. Only one decoded segment is allocated per call.

## Reproduction

```sh
cargo test --locked -p shachofen-carrier
python tools/v2_carrier.py | diff - crates/shachofen-carrier/tests/vector.pgn
cargo run --locked --release -p shachofen-carrier --example capacity
```

The Python fixture uses python-chess, explicit interval cuts and byte strings.
The fixture file omits the final blank separator, restored by the Rust test.
The benchmark compares one deterministic 64 KiB input without container,
encryption or parity overhead and verifies v2 recovery.

| Codec | Games | Plies | PGN bytes |
|---|---:|---:|---:|
| v0 | 643 | 134730 | 893936 |
| v2 draft | 567 | 118778 | 764670 |

This sample carries 13.43% more bits per ply. Different PGN tags also affect
the text size. Results depend on input and framing.
