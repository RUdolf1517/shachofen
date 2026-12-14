# ♟️ Shachofen — Chess encoding


**[2.0.0-alfa](https://github.com/RUdolf1517/shachofen/releases/tag/v2.0.0-alfa)** · [Remaining work and local 1 GiB checks](docs/remaining-2.0.0-alfa.md) · [SDK](docs/sdk.md)

Encode arbitrary files as sets of chess games in PGN format, and decode them
back losslessly.

> **Project status**
> The original Python implementation is **frozen and archived** in
> [`legacy/`](legacy). It remains fully usable and serves as the reference
> implementation for the Rust v0 codec.
>
> Rust encode and decode are available in development builds. See **[`docs/roadmap.md`](docs/roadmap.md)**.

> The [experimental v2 CLI](docs/v2-review.md) requires the `v2-draft` build feature. Use synthetic data only. Independent review is pending.

### Versioning at a glance

| Generation | Implementation | Format(s) | Release line |
|-----------:|----------------|-----------|--------------|
| 0 | Python reference in [`legacy/`](legacy) | v0 | tag `legacy-v0` |
| 1 | Rust rewrite (in progress) | v0 | `1.x.y` |
| 2 | Rust + experimental encrypted format | v0 and v2 | `2.x.y` |

There is **no format v1**: the Rust rewrite is a new implementation of format
v0. See [Versioning and release policy](docs/roadmap.md#14-versioning-and-release-policy)
for the full rules.

## How v0 works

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

## Rust development build

Install [rustup](https://rustup.rs/) and run from the repository root.
The workspace pins Rust 1.88.0 with rustfmt and Clippy.

```sh
cargo run --locked -p shachofen-cli -- --help
cargo test --locked --workspace
cargo install --locked --path crates/shachofen-cli
shachofen --version
```

## Use the Rust CLI

```sh
shachofen encode --stats legacy/test/krabs.png sample.pgn
shachofen inspect sample.pgn
shachofen decode sample.pgn recovered.png
cmp legacy/test/krabs.png recovered.png
shachofen encode legacy/test/test.txt - | shachofen decode - -
```

Encode and decode accept `--format v0`, `--stats`, `-q` / `--quiet` and
`-f` / `--force`. Files are created through a temporary file in the
destination directory. Replacement requires `--force`. A dash selects stdin
or stdout. Streamed stdout cannot be rolled back after an error. Check the
exit status before using the data. Diagnostics go to stderr.

Decode expects standard-start mainline SAN with a result marker per game.
Use `--strict-v0` to reproduce Python padding and incomplete-tail handling
on other legal games. Annotations, variations and custom start positions are
outside the supported PGN subset. Lines are limited to 64 KiB and games to
32,768 plies. Format v0 cannot detect all damage. Verify a separate checksum.

| Exit | Meaning |
|---|---|
| 0 | Success |
| 1 | I/O or overwrite refusal |
| 2 | Incorrect command or arguments |
| 3 | Malformed PGN or unsupported format |
| 4 | Illegal move |

See the [verification instructions](tools/README.md) and
[golden corpus](tests/fixtures/manifest.json).

## Frozen Python reference

Use Python 3.12 in a virtual environment and the pinned oracle dependency.

```sh
cd legacy
python -m pip install -r ../tools/requirements-oracle.txt

# Encode a file into PGN
python cli.py encode input_file.ext output.pgn

# Decode a PGN back into the original file
python cli.py decode output.pgn recovered_file.ext
```

See [`legacy/README.md`](legacy/README.md) for the original notes.

## Documentation

[User guide](docs/user-guide.md) · [Quick start](docs/quick-start.md) · [Migration](docs/user-guide.md#compatibility-and-migration) · [v2 release criteria](docs/v2-criteria.md)

| Document | Contents |
|----------|----------|
| [docs/README.md](docs/README.md) | Documentation index |
| [docs/roadmap.md](docs/roadmap.md) | Milestones and release policy |
| [docs/v1-criteria.md](docs/v1-criteria.md) | Release gate for the Rust `1.0.0` implementation of format v0 |
| [docs/format-v0.md](docs/format-v0.md) | Bit-format specification and test vectors |
| [docs/architecture.md](docs/architecture.md) | Rust architecture and Python baseline |
| [SECURITY.md](SECURITY.md) | Security policy and vulnerability reporting |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Contribution and compatibility rules |
| [CHANGELOG.md](CHANGELOG.md) | Release history |

## Security

Format v0 is **not encryption**: it has no key, no confidentiality and no
integrity protection. It is steganographic encoding, and anyone who knows the
scheme can decode a v0 PGN. The [v2 draft](docs/format-v2.md) supports ChaCha20-Poly1305 and
AES-256-GCM for synthetic tests. Read the [threat model](docs/threat-model.md).

Please report vulnerabilities privately according to [SECURITY.md](SECURITY.md),
not in a public issue.

## Repository layout

```
crates/          Rust core, CLI, draft container and chess carrier
tools/           Oracle, vectors, fuzzing and benchmarks
tests/fixtures/  golden payloads, PGNs and SHA-256 manifest
docs/            design, format spec, roadmap, v1 criteria and v2 design
legacy/          frozen Python implementation and sample payloads
.github/         CI, validation, packaging and templates
SECURITY.md      security policy and private vulnerability reporting
CONTRIBUTING.md  compatibility rules and contribution workflow
CHANGELOG.md     release history
```

## License

MIT — see [LICENSE](LICENSE).
