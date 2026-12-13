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

## Enforced limits and open policy

Each encoder call generates a fresh 28-byte salt and derives one file key.
The data counter starts at zero and the record count fits u32. The CLI
caps original input at 1 GiB. See [exact derivation](format-v2.md#file-key-and-counter).
The program has no shared key registry, usage counter across devices, expiry
or revocation mechanism. A per-test key is a conservative practice.
Independent review must set master-key lifetime, aggregate block and failed
verification budgets before production use. Track [K2 and K4](findings.md).
