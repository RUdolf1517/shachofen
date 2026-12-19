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
The candidate workflow also checks the inventory and compares two packages built from one executable.

```bash
set -eo pipefail
target=x86_64-unknown-linux-gnu
out=$(mktemp -d)
python tools/package_candidate.py "$target" --out "$out/first" --repeat-out "$out/second"
cmp "$out/first/shachofen-$target.tar.gz" "$out/second/shachofen-$target.tar.gz"
(cd "$out/first" && sha256sum -c *.sha256)
tar -xzf "$out/first/shachofen-$target.tar.gz" -C "$out"
python tools/check_candidate.py "$out/shachofen"
```

[Packaging](../tools/package_candidate.py) normalizes archive timestamps,
permissions and ownership. The repeat comparison tests packaging of one
binary. It does not show that independent compilations reproduce it.
The tool starts from a clean checkout, selects the executable reported by
a locked Cargo build in a fresh directory, and checks its CPU separately
from its target. Static musl builds require readelf and must have neither an
interpreter nor shared dependencies. Static linkage alone cannot identify
the libc implementation. The recorded Cargo target supplies that context.
The build JSON binds the compiler, revision, target, root features,
lockfile digest, binary digest and inventory digest. The extracted CLI
must report the expected revision, package version and v0-only format.

The CycloneDX component list covers Cargo normal and build dependencies
selected for the default CLI and target. Registry hashes identify crate
archives. It does not attest to the final executable or enumerate native
libraries. Separate SHA-256 files cover the tarball, build record and inventory.

## Stable release signatures

Before publishing a stable tag, require the applicable v1 and v2 gates,
an approved full commit ID and a trusted maintainer SSH public key.
Confirm its SHA256 fingerprint through an independent channel. The
release maintainer signs the annotated Git tag with that key and signs
the exact manifest with `ssh-keygen -Y sign -f "$SIGNING_KEY" -n "shachofen-release-$tag" "$dir/SHA256SUMS"`.
Keep the signing key outside the download directory. List only payloads
in the manifest. Upload the detached `SHA256SUMS.sig` beside it.

On a separate machine with the tag fetched, run from a trusted checkout
with the public key and previously confirmed fingerprint.

```bash
python tools/verify_release.py "$dir" "$tag" --before-publication \
  --key "$public_key" --fingerprint "$fingerprint" --commit "$reviewed_commit"
```

After publication, download the complete asset set into a fresh directory
and repeat without `--before-publication`. This also requires the Sigstore
bundle. If the job fails, suspend distribution, check the tag and manifest,
and retry the signing job only for unchanged inputs. Investigate any
mismatch and issue a new version for changed bytes. Never replace a tag
or overwrite a bundle. The legacy alpha is exempt from maintainer
signatures and remains a preview.

## Sigstore release checksums

[Sign release checksums](../.github/workflows/sign-release.yml) uses GitHub
Actions OIDC and Cosign 3.1.6. For a new release, upload all packages and
a SHA256SUMS file before publishing the draft. Use simple ASCII filenames
and one lowercase SHA-256, two spaces and the filename per line. Publish
through the UI or an authorized maintainer token. GitHub does not start
a second workflow for releases created with the default GITHUB_TOKEN.
Leave assets writable until the verified bundle is attached. For a manual
retry select the release tag as the workflow ref and supply the same tag
as input. The workflow never overwrites a bundle.

The existing v2.0.0-alfa predates this workflow. Its manual run uses main
and checks a pinned commit and manifest digest. This signs the file list
and checksums, leaving the original Git tag unsigned. It does not certify
the build process, external audit or stable release gates.

In an empty directory with gh, Cosign 3.1.6 and GNU sha256sum, download
all assets and verify the bundle before checking the packages.

```bash
set -e
repo=RUdolf1517/shachofen
tag=v2.0.0-alfa
ref="refs/tags/$tag"
if [ "$tag" = v2.0.0-alfa ]; then ref=refs/heads/main; fi
gh release download "$tag" --repo "$repo"
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity "https://github.com/$repo/.github/workflows/sign-release.yml@$ref" \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
sha256sum --strict --check SHA256SUMS
```

For a complete release download in its own directory, run
`python tools/verify_release.py DIRECTORY TAG` from a trusted checkout
with Python 3.11+ and Cosign on PATH. The tool checks the workflow
identity and issuer, the legacy preview manifest pin when applicable,
and exact file coverage. Keep the verifier outside the download directory.
Unsigned CI bundles cannot pass this release check.

Only use files explicitly listed in the verified manifest. See the
[Sigstore blob signing guide](https://docs.sigstore.dev/cosign/signing/signing_with_blobs/).
