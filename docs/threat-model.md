# Threat model for the encrypted draft

Applies to 0x87–0x8A with trusted local programs, an uncompromised OS
random source, private key storage and trusted temporary directories. The
sender and receiver share a secret. The intermediary can observe, replay,
replace, remove or reorder games and recalculate public checksums.
v0 and the plaintext 0x82 experiment offer no secrecy or authentication.

| Boundary | Intended property | Limit and verification |
|---|---|---|
| Input and key source | Credential bytes are interpreted exactly | Anyone with a copy can read and create archives. Password guesses can be checked offline |
| PGN to records | Reject inconsistent routing, preserve erasures by index | Tags and move text are public. A damaged header can prevent all recovery |
| Records to authenticated bytes | Verify every data tag including the empty record before release | CRC alone proves nothing about origin. See [vector checks](test-vectors.md) |
| Repair | Reauthenticate recovered data | Parity is public and unauthenticated. Altered parity can go unused or prevent repair |
| Stored bytes to output | Enforce size bounds and exact frame termination | I/O failures may leave partial stdout. Discard failed output |
| Local staging | Use trusted private storage | Process memory, temporary files, swap and backups may retain sensitive bytes |

## Residual risks

- A valid old archive can be replayed. A shared key identifies no particular
  sender. Require an authenticated external manifest for identity or freshness.
- Observers can see the marker, suite, KDF ID, salt, lengths, group layout,
  game count and timing. Compression can expose correlations. Do not mix
  secrets with attacker-controlled content when lengths are observable.
- Processing legal games, KDF work, disk staging and recovery cost resources.
  Apply external quotas and time limits before processing untrusted input.
  [CLI limits](v2-review.md#bounds-and-residual-risk) are rejection thresholds.
- No protection against compromised endpoints, copied credentials, repeated
  randomness after snapshot restoration, side-channel observation or deletion
  is claimed. No anonymity or indistinguishability from human play is claimed.

Keep incident details private under [the security policy](../SECURITY.md).
Open review decisions are tracked in [findings](findings.md).
