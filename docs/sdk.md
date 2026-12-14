# Encrypted bytes for backend and desktop prototypes

**Synthetic data only.** This draft has no independent cryptographic approval.
Keep test originals. Pin the same source revision across all clients.
There is no stable SDK or migration guarantee. See [findings](findings.md).

The helpers exchange binary draft 0x87 with ChaCha20-Poly1305, 64 KiB
chunks and a 32-byte raw key. The 8 MiB plaintext cap includes empty
messages. No passwords, PGN, compression or plaintext fallback.
Each example uses a disposable key for one round trip.

## Rust

Add a path dependency on the local checkout in Cargo.toml.

```toml
[dependencies]
shachofen-v2 = { path = "../shachofen/crates/shachofen-v2" }
getrandom = "0.3"
zeroize = "1.8"
```

```rust
use shachofen_v2::encrypted::messages::{open, seal};
use zeroize::Zeroizing;

fn main() -> std::io::Result<()> {
    let mut key = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *key).map_err(|_| std::io::Error::other("randomness unavailable"))?;
    let wire = seal(&key, b"example")?;
    let data = open(&key, &wire)?;
    assert_eq!(data.as_slice(), b"example");
    Ok(())
}
```

## Python and Node.js

Build from the repository root on the target machine. Windows uses the
.exe suffix. Run the cross-language checks with Python 3 and Node.js
(tested with Node 24).

```sh
cargo build --locked --release -p shachofen-v2 --example shachofen-bridge
python3 sdk/test_interop.py target/release/examples/shachofen-bridge
```

Copy the relevant adapter from [sdk](../sdk/) into your project.
Install the executable at an absolute path controlled by the application
owner. Never accept this path from a request or a desktop renderer.

```python
import secrets
from shachofen import Shachofen

api = Shachofen("/opt/shachofen/shachofen-bridge")
key = secrets.token_bytes(32)
wire = api.seal(key, b"example")
assert api.open(key, wire) == b"example"
```

```js
import { randomBytes } from 'node:crypto';
import { shachofen } from './shachofen.mjs';

const api = shachofen('/opt/shachofen/shachofen-bridge');
const key = randomBytes(32);
const wire = await api.seal(key, Buffer.from('example'));
const data = await api.open(key, wire);
```

Each call starts a process with a 30-second timeout. Its stdin contains
one operation byte (0 seal, 1 open), a big-endian u32 input length,
the key and the input followed by EOF. Consume stdout only on success.
Runtime and pipe copies may persist in memory. Avoid logging buffers.

- Backend applications should cap request bodies before buffering, limit
  concurrent workers and run blocking calls off the event loop. Authorize
  access before decryption. This API does not bind tenant IDs or detect replay.
- Desktop applications should keep keys and process creation inside a trusted
  worker or Electron main process. Expose only authorized application actions.
  Browser JavaScript cannot run this adapter.
- Persistent key storage, rotation, native packaging and atomic file output
  are outside this prototype. See [key handling](key-management.md).
