# Key handling for draft tests

Use only disposable synthetic inputs. The following operating practice
is guidance for the experiment. No production key lifetime is approved.

1. Generate a fresh 32-byte binary master key with the OS random source
   per test archive. See the [Bash example](user-guide.md#encrypted-experiment).
   Keep it in a private directory with access restricted to the test account.
   Hex text, Base64 and an appended newline change the input.
2. Alternatively use the terminal prompt or a private passphrase file of
   1–4096 bytes. No trimming or normalization occurs. A one-byte input can
   pass syntax checks while providing negligible protection. Use independent
   generated secrets. No environment variable or literal password flag exists.
3. Keep credentials separate from PGN files, logs, shell history, source
   trees and CI artifacts. Use trusted storage for temporary files and
   destinations. Treat memory dumps and unencrypted backups as sensitive.
4. Record the reader revision and credential identifier separately.
   Preserve access until the recovered bytes have been checked. Neither the
   software nor ECC can recover lost credentials.
5. Rotate by decoding privately, checking the result, re-encoding with a new
   independent secret, and verifying a second decode. Retire the old secret
   under local retention policy. Deleting a file cannot ensure physical erasure.

## Failure and compromise

OS randomness failure aborts encoding. Discard any failed stream. Do not
retry on a host suspected of repeating random state until its trusted
randomness has been restored. With a copied master key or passphrase, treat
all related archives as readable and replaceable. Isolate the source,
rotate credentials on a trusted host and reassess provenance using external
records. Rotation cannot restore confidentiality of previously copied data.

## Enforced limits and operator policy

For a synthetic campaign, assign a credential to one writer and one archive.
Treat even a failed encryption attempt as consuming that assignment.
Use a fresh credential for the next encoding. Retain the previous credential
only to check or recover the original. Stop automated retries on the first
authentication failure and check the credential source and archive provenance.
These operational rules require coordination outside the program.

Both encrypted writers and readers enforce a 1 GiB uncompressed data limit
or 1,040 MiB of stored bytes for a compressed frame including its prefix.
The CLI checks the original size separately. There are at most 266,240
data counters per file key and at most 798,720 tag checks per decode,
including repair and release. See the [per-suite calculations](security-evidence.md#file-keys-and-bounds).
These limits apply per operation. Lower caller limits still apply.

The program cannot observe other processes, key copies or repeated invocations.
It has no shared key registry, global retry count, expiry or revocation mechanism.
Independent review must set master-key lifetime, aggregate block and failed
verification budgets before production use. Track [K2 and K4](findings.md).
