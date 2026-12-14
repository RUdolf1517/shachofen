# Shachofen quick start

The default v0 format stores data in chess games. **Anyone can recover the
contents.** Keep a separate checksum to verify recovery. Use only synthetic
data with the encrypted v2 experiment while independent review is pending.

## Build and verify a round trip

Run these commands from the repository root with rustup and a system compiler.
On Windows install MSVC Build Tools and the Windows SDK. On macOS install
Command Line Tools. Choose unused output filenames.

```bash
cargo install --locked --path crates/shachofen-cli
shachofen --version
shachofen encode legacy/test/test.txt example.pgn
shachofen inspect example.pgn
shachofen decode example.pgn recovered.txt
cmp legacy/test/test.txt recovered.txt
```

In PowerShell compare hashes with
`Get-FileHash legacy/test/test.txt,recovered.txt`. Existing files require
`--force` to overwrite. Discard stdout if a command exits with an error.

## Try encrypted data

Follow the [encrypted example](user-guide.md#encrypted-experiment) to build
in a separate directory. Specify `--format v2` when writing. When reading,
`--format auto` requires a v2 marker. Select `--format v0` for legacy v0
files. Preserve PGN tags and line endings.

A raw key file must contain exactly 32 bytes. Every passphrase byte counts,
including a trailing newline. Inspection without a key reports
`authenticated=unchecked`. With a key, look for exit code 0 and
`authenticated=data`. Automatic record recovery cannot recover a lost
key. Compression reveals compressed length. Temporary files may contain
plaintext.

For drafts 0x83–0x86, keep the original and extract it with the original
program version into a private directory. Verify the checksum, encode with
a current profile (0x87–0x8A), then decode and compare the recovered bytes.

Exit codes 1–4 indicate I/O, argument, format and illegal move errors,
respectively. Codes 5–7 indicate authentication failure, failed verification
with missing records or a credential source error. See
[troubleshooting](user-guide.md#troubleshooting-and-faq) and
[release criteria](v2-criteria.md).
