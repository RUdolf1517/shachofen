# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
for the tool release. The wire-format version is independent of the release
version; see [docs/roadmap.md §14](docs/roadmap.md#14-versioning-and-release-policy).

## [Unreleased]

## [2.0.0-alfa] - 2026-12-14

Experimental, unsigned preview for synthetic data. Default PGN v0 is public.
See [remaining work](docs/remaining-2.0.0-alfa.md) for limitations.

- Added Rust byte helpers, bounded Python and Node clients and desktop workers.
- Added offline installation checks and local binary and PGN 1 GiB tests.

### Added

- Draft review register, release criteria, English and Russian usage guides,
  migration instructions and a profile measurement tool.
- Archive vectors for 0x88–0x8A, a documentation checker and a local
  packaging tool with a Cargo component inventory and repeat packaging check.

- Stream v2 ciphertext by record, spool parity and repairs on disk, and opt into Zstd before encryption with `--compress`.

- Experimental `v2-draft` CLI feature for authenticated PGN archives, metadata inspection and erasure recovery. See [review limits](docs/v2-review.md).

- Rust development CLI for format v0 with streaming encode and decode,
  atomic file replacement, strict legacy decoding and byte statistics.
- Python oracle, fixture hashes, differential and property tests, fuzz
  targets, benchmarks and candidate packaging workflows.

- `docs/` documentation set: architecture audit, normative format v0
  specification with test vectors, Rust rewrite roadmap, and the format v2
  design.
- `docs/v1-criteria.md`: the release gate for the Rust 1.0 implementation.
- `SECURITY.md` and `CONTRIBUTING.md`.
- Versioning and release policy: format versions (`v0`, `v2`, …) are separate
  from tool releases (`0.x`, `1.x`, `2.x`); there is no format v1.
- Issue and pull-request templates.

### Changed

- Experimental profiles 0x87–0x8A derive a per-file key with HKDF-SHA-256.
  Decode 0x83–0x86 archives with their original build before re-encoding.

- The original Python implementation is frozen and moved to `legacy/`; it
  remains the compatibility oracle for format v0.
- The Python oracle dependency is pinned to `chess==2.0.0` for
  reproducible fixtures.

### Deprecated

- Nothing yet.

### Removed

- Nothing yet.

### Fixed

- Nothing yet.

### Security

- Apply draft size and passphrase limits to library callers as well as the CLI.
  Oversized experimental archives may need the original library reader.
- Guard staging buffers, enable supported MAC cleanup features and require
  private unlinked scratch files on Unix. See [local checks](docs/security-evidence.md).

- Format v0 is **not encryption** and provides no confidentiality or integrity.
  Authenticated encryption is available only in the unpublished `v2-draft` build.

## [legacy-v0]

The frozen Python reference implementation, kept for compatibility testing.
There is no SemVer release for this line; the git tag is `legacy-v0`.

[Unreleased]: https://github.com/RUdolf1517/shachofen/compare/main...HEAD
[legacy-v0]: https://github.com/RUdolf1517/shachofen/tree/legacy-v0/legacy
