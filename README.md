# ♟ Shachofen

Shachofen turns any file into one or more chess games in Portable Game Notation (PGN). Decode the games to recover the original bytes.

[Download 2.0.0-alfa](https://github.com/RUdolf1517/shachofen/releases/tag/v2.0.0-alfa) · [Verify downloads](docs/release-process.md#sigstore-release-checksums) · [CLI guide](docs/user-guide.md) · [SDK examples](docs/sdk.md) · [Documentation](docs/README.md)

## Read a message from a chess game

These ten moves encode the five bytes of `Hello`. With the CLI on your path, try this in Bash:

```bash
printf '%s\n' '1. b3 d5 2. Bb2 Nc6 3. Bc3 Bf5 4. Bb4 Be6 5. d3 Nxb4 *' | shachofen decode - -
```

To see the full PGN, including its headers, run the conversion in reverse:

```bash
printf 'Hello' | shachofen encode - -
```

At each position, Shachofen sorts the legal moves and assigns each a bit code. The next bits of the file select a move. The decoder reconstructs the same list as it replays the game. If the game ends before the file does, encoding continues from a fresh board.

> [!WARNING]
> **The default v0 format is public.** Anyone can decode it, and some edits can change the recovered bytes without an error. Keep a separate checksum.
>
> **Encrypted v2 and the SDK are experimental.** Use synthetic data only. Independent cryptographic review is pending. Keep the originals and the exact program version used to create each test archive.

## Choose a starting point

| Goal | Use | Output |
|---|---|---|
| Turn files into chess games | [Default CLI](#install-the-cli) | Public v0 PGN |
| Experiment with encrypted games and recovery | [CLI with v2 enabled](#try-encrypted-pgn) | Encrypted draft PGN |
| Exchange encrypted messages in a backend or desktop app | [Rust, Python or Node.js SDK](#use-the-sdk) | Binary messages up to 8 MiB each |

The release number identifies the software. Even in **2.0.0-alfa**, the CLI writes v0 unless you explicitly select v2. There is no v1 wire format.

## Install the CLI

**Linux x86-64 GNU:** [Download the alpha](https://github.com/RUdolf1517/shachofen/releases/tag/v2.0.0-alfa) and [verify the signed checksums](docs/release-process.md#sigstore-release-checksums). Extract the native archive and put `shachofen` on your path. It includes the experimental v2 feature.

**Build from source:** Install [rustup](https://rustup.rs/) and the [native build tools](docs/user-guide.md#install-from-a-checkout) for Linux, macOS or Windows. From the repository root, install the v0 CLI with the pinned Rust 1.88.0 toolchain:

```bash
cargo install --locked --path crates/shachofen-cli
shachofen --version
```

### Round-trip a file

Run this Bash example from the repository root. It uses a bundled image and a fresh directory so you can inspect both files.

```bash
set -euo pipefail
work=$(mktemp -d)
shachofen encode --stats legacy/test/krabs.png "$work/image.pgn"
shachofen inspect "$work/image.pgn"
shachofen decode "$work/image.pgn" "$work/recovered.png"
cmp legacy/test/krabs.png "$work/recovered.png"
printf 'Files match. Inspect them in %s\n' "$work"
```

- A dash selects stdin or stdout. Discard streamed output if the command fails.
- Existing files require `--force` to replace. Diagnostics go to stderr.
- Preserve move order, game boundaries and result markers. Annotations, variations and custom starting positions fall outside the [supported v0 subset](docs/format-v0.md).

See [troubleshooting and exit codes](docs/user-guide.md#troubleshooting-and-faq) for malformed PGN, illegal moves and failed authentication.

## Try encrypted PGN

Use the Linux alpha binary or [build with `v2-draft`](docs/user-guide.md#install-from-a-checkout). Run the following in Bash from the directory containing the executable. Check that the version reports `experimental v2`.

```bash
set -euo pipefail
./shachofen --version
umask 077
demo=$(mktemp -d)
printf 'synthetic example' > "$demo/input"
head -c 32 /dev/urandom > "$demo/key"
./shachofen encode --format v2 --key-file "$demo/key" "$demo/input" "$demo/game.pgn"
./shachofen inspect --format v2 --key-file "$demo/key" "$demo/game.pgn"
./shachofen decode --format v2 --key-file "$demo/key" "$demo/game.pgn" "$demo/output"
cmp "$demo/input" "$demo/output"
printf 'Files match. Test files and disposable key are in %s\n' "$demo"
```

Keyed inspection should exit successfully and report `authenticated=data`. Without a key, `authenticated=unchecked` leaves authenticity unknown. Recovery records cannot replace a lost key. See [key handling](docs/key-management.md) and [compression and recovery options](docs/user-guide.md#encrypted-experiment).

## Use the SDK

The SDK encrypts bytes directly without converting them to chess games. All three clients use draft profile `0x87`, a 32-byte raw key and ChaCha20-Poly1305.

| Environment | What to use |
|---|---|
| [Rust](docs/sdk.md#rust) | Call `seal` and `open` from `shachofen_v2::encrypted::messages`. |
| [Python](docs/sdk.md#install-local-adapters) | Install the wheel and pass the absolute path to the matching `shachofen-bridge` executable. |
| [Node.js](docs/sdk.md#python-and-nodejs) | Install the npm tarball and use the same native bridge. Browser JavaScript cannot launch it. |
| [Desktop](docs/sdk.md#desktop-workers) | Use a Python worker or Electron main process for file operations and key storage. |

Reuse one Python or Node.js client per backend worker. Each client defaults to four concurrent calls and returns `BusyError` when all slots are occupied. The [1 GiB validation results](docs/remaining-2.0.0-alfa.md#local-validation) cover separate CLI and Rust library paths. The SDK message limit remains **8 MiB**.

## Repository layout

| Directory | Contents |
|---|---|
| [crates/](crates/) | Rust CLI, v0 codec, encrypted containers and chess carrier |
| [sdk/](sdk/) | Python and Node.js adapters, desktop helpers and integration tests |
| [tests/fixtures/](tests/fixtures/) | Original files, expected PGNs and checksum manifest |
| [tools/](tools/) | Compatibility checks, measurements and packaging scripts |
| [legacy/](legacy/) | Frozen Python v0 implementation and sample files |

## Development and review

```bash
cargo test --locked --workspace
cargo test --locked --workspace --all-features
python3 tools/check_docs.py
```

- **Formats and compatibility** — [v0 specification](docs/format-v0.md) · [v2 drafts](docs/format-v2.md) · [Migration](docs/user-guide.md#compatibility-and-migration) · [Frozen Python reference](legacy/README.md)
- **Validation** — [Test vectors](docs/test-vectors.md) · [Benchmarks](docs/benchmarks.md) · [Remaining work](docs/remaining-2.0.0-alfa.md)
- **Security** — [Threat model](docs/threat-model.md) · [Review findings](docs/findings.md) · [Report a vulnerability privately](SECURITY.md)
- **Project** — [Contributing](CONTRIBUTING.md) · [Roadmap](docs/roadmap.md) · [Changelog](CHANGELOG.md) · [MIT license](LICENSE)
