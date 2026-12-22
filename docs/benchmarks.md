# Profile measurements

## Local development sample

Linux x86-64, Rust 1.88.0 release build with `v2-draft`, Python 3.12,
2026-12-13. Working tree based on 72c2d10 with local HKDF changes.
Executable SHA-256 `4bf3f7598a7267e4ef43590f153bb8727974584b12dfc5c5f80cdf32d06656d9`.
Each cell is one verified run under concurrent test and fuzz load.
Do not use these timings as throughput acceptance results.

| Profile | 1 KiB random → PGN bytes | 1 KiB zeros → PGN bytes | 1 MiB random → PGN bytes | Games for 1 MiB | Encode / decode seconds for 1 MiB |
|---|---:|---:|---:|---:|---:|
| v0 | 14,078 | 26,194 | 14,296,760 | 10,165 | 16.723 / 3.391 |
| 0x87 | 12,698 | 12,542 | 12,232,280 | 9,258 | 22.716 / 24.113 |
| 0x88 | 1,546,043 | 1,534,782 | 15,274,975 | 11,601 | 27.137 / 25.804 |
| 0x89 | 12,940 | 1,347 | 12,220,194 | 9,278 | 19.130 / 20.450 |
| 0x8A | 1,537,078 | 1,530,949 | 16,794,443 | 12,856 | 28.100 / 29.329 |

The default two parity shards add 131,184 binary bytes per group even for
a tiny file. One MiB exactly fills two groups at 64 KiB per record. Framing
and compression overhead can push incompressible data into a third group.
PGN sizes change with the random salt. v0 and v2 also use different carriers,
so the difference between them cannot isolate the cost of AEAD.

For the 1 MiB random case, sampled temporary storage during decode reached
1,052,672 bytes for 0x87 and 2,494,464 bytes for 0x8A. Child peak RSS was
18,920 KiB for every profile, consistent with a shared launcher high-water
mark. Use isolated process measurements for the memory gate.

## Reproduction and remaining matrix

Use Linux with /proc, Python 3.12, an idle machine and private temporary
storage. The [measurement tool](../tools/measure_profiles.py) tests v0,
both parity settings and both compression settings. It uses deterministic
payloads, disposable raw keys and default ChaCha20-Poly1305. It checks
SHA-256 and reports CSV only after successful recovery.

```bash
set -eo pipefail
cargo build --locked --release --target-dir target/draft -p shachofen-cli --features v2-draft
bin=target/draft/release/shachofen
python tools/measure_profiles.py "$bin" --bytes 1024 1048576
python tools/measure_profiles.py "$bin" --kind zeros --bytes 1024 1048576
```

For the remaining sizes use `--bytes 10485760 104857600 1073741824`
for both input kinds. Select individual runs with `--profiles 0x8A`.
Budget disk for source, PGN, temporary data and recovered output.
A PGN may be many times larger than its source. Verify free space first.
Record the CPU, RAM, OS, compiler, binary hash, filesystem and background
load. Run each combination at least three times and report median and range.
Compute payload KiB/s as bytes divided by 1024 and elapsed seconds.

Elapsed seconds and per-child RSS use blocking Linux wait4 independently
of storage polling. Temporary usage samples allocated blocks
of open files under TMPDIR every 10 ms, excludes the destination and can
miss peaks. Readable blocks survive descriptor closure as a lower bound.
Zero records an observed zero. A blank field means no usable sample,
and persistent access denial fails the run. The [v1 resource gate](v1-criteria.md)
uses separate streaming measurements. The 10 MiB, 100 MiB and 1 GiB draft
matrix, other platforms, AES comparison, password calibration and isolated
memory measurements remain open. See [v0 baseline](architecture.md#development-measurements).

## v0 streaming evidence

Run `python3 tools/check_streaming.py target/release/shachofen --corpus`
on Linux with GNU cmp. The collector pipes each legacy file and a 1 GiB
zero payload through both processes. It compares all bytes and records
per-child wait4 peak RSS, elapsed time, executable identity and runner
details in `streaming.json`. Peak RSS may include launcher memory before
exec. The extended CI job retains the report and rejects a peak of
32 MiB or more for either process on the 1 GiB sample. Shared runners
remain unassessed against the reference machine. Use `--mib 1` for a
short smoke test. Only the full size accepts `--reference`.

## Candidate runs

Dispatch [Profile benchmarks](../.github/workflows/benchmarks.yml) at the
candidate revision. Choose `files` for 1 KiB through 100 MiB, `stream`
for 1 GiB or `both` for the whole matrix. Each selection runs 15 jobs.
Use results only from successful jobs. Partial artifacts are retained for
diagnostics and do not count as complete samples.

Run three samples per profile on Linux for both input kinds. For the
1 GiB case use the [streaming pipeline](../tools/stream-profile.sh) to
avoid storing the PGN. For example, after building the draft binary above:

```bash
bash tools/stream-profile.sh "$bin" 0x8A random 1073741824
```

Fields are profile, input kind, input bytes, PGN bytes and elapsed nanoseconds.
The timer covers both processes, the pipe and byte comparison. Record the
revision, binary hash and host alongside the results. Keep pipeline times
separate from file-based encode and decode timings.

## Compressed zero-filled inputs on Linux

[Raw samples](compressed-zeros.csv) were collected on Linux x86-64 at
509f50d, Rust 1.88.0 release with v2-draft, Python 3.12. The CLI SHA-256
was `4b25a72d1f97820444c5663c1fb0bf0dc8b20fafc1bb8184fd76c3b3029f026e`.
Run the following command three times with the release binary.

```bash
python3.12 tools/measure_profiles.py target/release/shachofen --profiles 0x89 0x8A --kind zeros --bytes 10485760 104857600 1073741824
```

These file-based CLI samples verify recovery by SHA-256. They ran under
concurrent build and test load. Temporary storage for decoding can exceed
the plaintext size even when PGN is small. RSS includes launcher effects.
Random payloads, other profiles and isolated resource gates remain open.
The 8 MiB SDK message limit is unchanged.

Before timing, both profile tools encode a four-byte probe and inspect
the result. The v2 check requires the requested draft, cipher, compression,
chunk size, parity and intact authenticated data. The stream check only
buffers the probe. Run `python3 tools/measure_profiles.py target/release/shachofen --probe-only`
to check all profiles without recording measurements. Use an explicit
path such as `./shachofen` to select a local build over a PATH entry.
