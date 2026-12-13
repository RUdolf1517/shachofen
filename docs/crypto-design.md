# Cryptographic design decisions

The [wire specification](format-v2.md) defines exact bytes. This document
explains choices for the unpublished draft. Review assumptions against the
[threat model](threat-model.md) before approving them.

| Choice | Reason | Trade-off or review item |
|---|---|---|
| ChaCha20-Poly1305 by default | Portable authenticated encryption with no AES instruction requirement | Review target-specific implementations and timing. See [RFC 8439](https://www.rfc-editor.org/rfc/rfc8439.html) |
| Optional AES-256-GCM | Alternative for deployments with suitable acceleration | Review hardware dispatch, IV construction and per-key limits under [SP 800-38D](https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication800-38d.pdf) |
| Argon2id before HKDF | Adds memory and CPU cost to each password guess | 64 MiB, three passes and one lane are fixed for reproducibility. The second [RFC 9106 §4](https://www.rfc-editor.org/rfc/rfc9106.html#section-4) profile uses four lanes. See the [calibration and compatibility decision](security-evidence.md#password-calibration) |
| HKDF-SHA-256 | Derive one file key and separate suites, profiles and credential types | The label and context must be identical across implementations. Review the shared salt prefix and dependency state. See [RFC 5869](https://www.rfc-editor.org/rfc/rfc5869.html) |
| 224-bit salt | Reuses the existing 28-byte header region for fresh context with no size increase | Independence depends on the OS RNG. The [salt collision bound](format-v2.md#file-key-and-counter) does not bound all cryptographic failures |
| 96-bit nonce from data index | Both suites use the same width. An injective u32 counter suffices within a file | Never restart the counter per group. Cross-file safety depends on distinct keys |
| Full tags and canonical AAD | Bind layout and index, including for empty input. Zeroing local checksum fields removes a circular dependency | CRC remains public. Modifying the global header changes AAD |
| Systematic Reed–Solomon | Restore erased ciphertext records before verifying recovered tags. An 8+2 layout tolerates two erasures per complete group with intact routing and adequate valid parity | Partial groups still pay for full parity. Forged parity can disrupt recovery |
| Optional whole-stream Zstd | Exploits repetition across records before encryption | Requires staging and bounded decompression, exposes stored size and prevents direct random access to the original bytes |

The use of standard primitives does not establish protocol security.
Dependency-owned key schedules and native code require separate assessment.
The [review register](findings.md) records remaining decisions.
