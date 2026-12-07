# ♟️ Shachofen — Chess Encryption

Encode arbitrary files as sets of chess games in PGN format, and decode them
back losslessly.

> **Project status**
> The original Python implementation is **frozen and archived** in
> [`legacy/`](legacy). It remains fully usable and serves as the reference
> implementation for the upcoming Rust rewrite.
>
> The Rust rewrite is planned in detail in **[`docs/roadmap.md`](docs/roadmap.md)**.

## How it works

Every legal move in a position is assigned a binary code based on its index in
the lexicographically sorted list of legal moves. The file's bits are consumed
in chunks, and each chunk selects one move. When a game reaches a terminal
position (or the payload ends), a PGN game is emitted and the board resets.

The result is a valid PGN file whose games, when replayed, reconstruct the
original bytes. It is steganography, not cryptography: there is no key and no
integrity check.

- Format specification: [`docs/format-v0.md`](docs/format-v0.md)
- Implementation audit: [`docs/architecture.md`](docs/architecture.md)
- Rust rewrite roadmap: [`docs/roadmap.md`](docs/roadmap.md)

## Usage (current Python version)

```sh
cd legacy
pip install -r requirements.txt

# Encode a file into PGN
python cli.py encode input_file.ext output.pgn

# Decode a PGN back into the original file
python cli.py decode output.pgn recovered_file.ext
```

See [`legacy/README.md`](legacy/README.md) for the original notes.

## Documentation

| Document | Contents |
|----------|----------|
| [docs/README.md](docs/README.md) | Documentation index |
| [docs/roadmap.md](docs/roadmap.md) | Rust rewrite plan and milestones |
| [docs/format-v0.md](docs/format-v0.md) | Bit-format specification |
| [docs/architecture.md](docs/architecture.md) | Python implementation audit and baseline |

## Repository layout

```
docs/     design, format spec and roadmap
legacy/   frozen Python implementation and sample payloads
```

## License

MIT — see [LICENSE](LICENSE).
