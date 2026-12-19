# Fuzzing and evidence

Run from the root of a clean checkout on Linux. Use synthetic fixtures.
Each invocation of the [runner](../tools/fuzz-review.sh) starts a separate
corpus and records environment, revision, lockfile hashes and statistics
in a new directory under `target/review`.

```bash
set -e
rustup toolchain install nightly --profile minimal
cargo +nightly install cargo-fuzz --version 0.13.2 --locked
for target in decode pgn container encrypted carrier ecc; do
  bash tools/fuzz-review.sh --evidence "$target" 60
done
```

| Target | Checked property |
|---|---|
| decode | Default and strict v0 readers return normally |
| pgn | Mainline parser returns normally |
| container | Successful 0x82 decode re-encodes identically |
| encrypted | Rejected raw-key binary input releases no bytes |
| carrier | Generated segments round-trip and text parsers return normally |
| ecc | Synthetic damaged archives recover exactly or release no bytes |

Without `--evidence` the runner permits exploratory changes and omits
`duration.txt`. Evidence mode checks tracked and non-ignored untracked
files, HEAD and both lockfiles before and after the run. The initial
corpus digest covers sorted SHA-256 lines including seed names. Only
`environment.txt` and `duration.txt` (executions and elapsed seconds)
are public CI artifacts. Keep raw logs and mutated corpora private.

For a continuous day replace 60 with 86400. Running the six commands
serially needs at least six days. For parallel v0 evidence use **Extended
v0 checks** in Actions. It runs decode and pgn. Run container, encrypted,
carrier and ecc separately using the runner above. Each v0 target has six
four-hour jobs. Record that result as 24 aggregate runner-hours per
target. A continuous 24-hour claim requires a continuous log. The v1
gate tracks decode and pgn separately. Report both duration and topology.

For release evidence require the candidate SHA, clean sources, matching
lock hashes, exact nightly and cargo-fuzz versions, corpus source,
nonzero execution count, requested duration, successful exit and no
unresolved failures. Retain the environment file, logs and exit status
outside ephemeral runners. Do not combine old and new key schedules,
cancelled runs or duplicate retries. Record any crash privately with
the relevant artifact, add a regression test and repeat the affected run
after a fix. Do not attach real credentials or private inputs to CI.

The binary harness uses a raw key. Separate tests cover password mode,
compression and staged CLI output. Fuzzing cannot establish protocol
security, constant-time behavior or completeness of the reviewed cases.
