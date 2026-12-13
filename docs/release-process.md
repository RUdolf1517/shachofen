# Release procedure

The release maintainer starts with the [version policy](roadmap.md#14-versioning-and-release-policy)
and selects [v1](v1-criteria.md) or [v2](v2-criteria.md). Candidate archives
are internal validation outputs. Current packaging builds the default v0
CLI only. A v2 release requires a reviewed stable configuration and updated
inventory and smoke tests for its enabled features.

## Candidate record

Capture release identifier, full commit, clean status including untracked
files, target triple, build OS, compiler and linker versions, Cargo features,
both lockfile hashes, tool versions, CI URLs and reviewer. Keep test evidence
and the exact source archive alongside the record. Any candidate built with
uncommitted source changes needs rebuilding before approval.

1. Run [CI](../.github/workflows/ci.yml), [vectors](test-vectors.md),
   [extended validation](../.github/workflows/validation.yml), dependency
   checks, [resource tests](benchmarks.md) and [fuzzing](fuzzing.md).
   Record exclusions, failures and rerun IDs.
2. Run [candidate packaging](../.github/workflows/candidates.yml) for Linux
   musl and macOS on x86-64 and ARM64, and Windows x86-64 MSVC. Test the
   extracted executable on the matching platform. Confirm help, version,
   round trips, overwrite refusal and compatibility with the last RC.
3. Review the Cargo component list, registry checksums and licensing.
   Inventory native libraries, bundled C sources, toolchains and OS runtime
   dependencies separately. Retain both lockfile audits and dependency
   policy output. Resolve unexpected differences before signing.
4. Repeat builds in independent clean directories with the same revision,
   target, toolchain, dependencies, environment and path mapping. Compare
   binary and archive SHA-256 values separately. Record any mismatch and
   investigate build paths, timestamps, debug data and linker metadata.
5. After gate approval, the authorized maintainer signs the release tag
   and checksum manifest with the release key. Verify the tag, detached
   signature and hashes against a previously trusted fingerprint on a
   separate machine before publishing. Retain signing identity and approval.
   Publish release notes, limitations, checksums, inventory and upgrade
   instructions. Never reuse a released tag for different bytes.

## Local packaging check

Example for a Linux x86-64 GNU host with Python 3.12. Use a fresh directory.
The Actions matrix selects its own matching target and executable suffix.
The inventory and repeat packaging checks below run separately from Actions.

```bash
set -eo pipefail
target=x86_64-unknown-linux-gnu
cargo build --locked --release -p shachofen-cli --target "$target"
out=$(mktemp -d)
for name in first second; do
  python tools/package_candidate.py "target/$target/release/shachofen" "$target" --out "$out/$name"
done
cmp "$out/first/shachofen-$target.tar.gz" "$out/second/shachofen-$target.tar.gz"
(cd "$out/first" && sha256sum -c *.sha256)
tar -xzf "$out/first/shachofen-$target.tar.gz" -C "$out"
python tools/check_candidate.py "$out/shachofen"
```

[Packaging](../tools/package_candidate.py) normalizes archive timestamps,
permissions and ownership. The repeat comparison tests packaging of one
binary. It does not show that independent compilations reproduce it.
The CycloneDX component list covers Cargo normal and build dependencies
selected for the default CLI and target. Registry hashes identify crate
archives. It does not attest to the final executable or enumerate native
libraries. The separate SHA-256 files cover the tarball and inventory.
