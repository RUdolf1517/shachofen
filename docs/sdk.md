# Encrypted bytes for backend and desktop prototypes

**Synthetic data only.** This draft has no independent cryptographic approval.
Keep test originals. Pin the same source revision across all clients.
There is no stable SDK or migration guarantee. See [findings](findings.md).

The helpers exchange binary draft 0x87 with ChaCha20-Poly1305, 64 KiB
chunks and a 32-byte raw key. The 8 MiB plaintext cap includes empty
messages. No passwords, PGN, compression or plaintext fallback.
Each example uses a disposable key for one round trip.

## Version matching

Treat a draft SDK as one revision-specific unit. Rust and Node use
`2.0.0-alfa` and Python uses the equivalent preview spelling `2.0.0a0`.
The SDK build checks these versions against the workspace, records the
target, bridge digest and adapter versions, and requires private npm
metadata. Use the same revision even when two builds share a version.
Keep the original reader and recovery material until a new reader has
passed recovery checks. A stable SDK needs the applicable v1 and v2
release gates and [signed download verification](release-process.md).
Candidate archives are internal test inputs.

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

Reuse one client per backend worker. Each client defaults to four concurrent
Rust processes across seal and open combined. Configure it with
`Shachofen(binary, max_concurrent=2)` or `shachofen(binary, { maxConcurrent: 2 })`.
Excess calls immediately raise or reject with `BusyError` without queuing.
Import that class from the same module as the client. A backend can return
HTTP 503 and avoid logging the input. Creating a client for every request
defeats this limit. Multiple workers have separate budgets.

Each accepted call starts a process with a 30-second timeout. Its stdin contains
one operation byte (0 seal, 1 open), a big-endian u32 input length,
the key and the input followed by EOF. Consume stdout only on success.
Runtime and pipe copies may persist in memory. Avoid logging buffers.

- Backend applications should cap request bodies before buffering, limit
  concurrent workers and run blocking calls off the event loop. Authorize
  access before decryption. This API does not bind tenant IDs or detect replay.
- Desktop applications should keep keys and process creation inside a trusted
  worker or Electron main process. Expose only authorized application actions.
  Browser JavaScript cannot run this adapter.
- Production key management, rotation and signed installers
  are outside this prototype. See [key handling](key-management.md).

## Desktop workers

The [Python worker](../sdk/desktop.py) accepts a keyring backend. Install
the optional Python package `keyring` and provision the native service
(Secret Service, macOS Keychain or Windows Credential Manager). A missing
service is a hard failure. Run on a worker thread with a threading.Event.

```python
from threading import Event
from desktop import Desktop, system_store

stop = Event()
worker = Desktop(api, system_store(), "org.example.demo")
identifier = worker.encrypt(b"example", "demo.enc", stop)
worker.decrypt(identifier, open("demo.enc", "rb").read(), "demo.out", stop)
```

Record the returned identifier in private application metadata. If
`CommittedCleanupError` is raised, the destination is already published.
For encryption, save `error.identifier` and keep its credential. Remove
the extra private hard link at `error.temporary_path` once possible.
Decryption can raise the same exception with a null identifier and a
temporary copy of plaintext. Avoid retrying publication in either case.

Use a
separate service namespace per application. In Rust run the byte API in a
blocking worker and obtain keys through your host's credential provider.
In Electron, after app readiness, use [desktop.mjs](../sdk/desktop.mjs)
in the main process with Electron safeStorage.

```js
import { desktop } from './desktop.mjs';
import { safeStorage } from 'electron';
import { readFile } from 'node:fs/promises';

const worker = desktop(api, safeStorage);
const { signal } = new AbortController();
await worker.encrypt(Buffer.from('example'), 'demo.enc', 'demo.key', signal);
await worker.decrypt(await readFile('demo.enc'), await readFile('demo.key'), 'demo.out', signal);
```

Use a private working directory with restrictive inherited ACLs. Bound file
reads for untrusted inputs before invoking these examples. Each encryption
uses a new key. Keep wrapped keys separate from ciphertext. The two
storage adapters have different key management and exchange no credentials.
Cancellation is cooperative before publication. A hard link publishes a
fully written temporary file without replacement. Filesystems without hard
links fail. A crash or cleanup error can leave staging files or an already
published result. A failed operation may leave an unused key. Retain the
source and reconcile entries before deleting anything. The default tests use substitutes for native stores.
The Python worker rolls back newly stored credentials on cancellation
before linking and on a destination collision. Other errors may leave
credentials. The Electron worker verifies key wrapping before publishing
the wrapped key. A failed second publication can leave that key file.

### Native storage checks

On Linux install GNOME Keyring, D-Bus, gdbus and Python keyring. Run
`bash tools/check_secret_service.sh` after building the release bridge.
It uses a disposable home and private bus. With Python 3.10, Ubuntu 22.04
and GNOME Keyring 40 the test recovered 65,537 random bytes with a fresh
provider object, checked private file modes, removed the test credential
and verified absence. A separate unavailable-bus test produced no file.

For Windows and macOS use a disposable OS account with Python keyring.
Run `python sdk/test_native_store.py PATH_TO_BRIDGE` with the native binary.
The hosted SDK jobs use disposable runner accounts, a temporary macOS
keychain and the downloaded bridge. They check cancellation after storage,
collision rollback, recovery with a fresh provider and deletion. Keep
the job results with the candidate. These tests do not establish Windows
ACL policy or exercise a live Electron runtime.

## Draft distribution

Use a clean checkout and build locally with Python 3.12+ and Node 24.
Run `bash tools/check_sdk.sh` (set PYTHON to select the interpreter).
This compares two packages of one binary, checks the Rust component
inventory and runs the adapters in a fresh directory. Archive names
include the full source revision and native target. Keep the adapters and
binary together. No compatibility across revisions is guaranteed.
Checksums do not authenticate the publisher. These packages are unsigned
development artifacts. The optional keyring and Electron host are external
dependencies outside the Rust inventory.

The CI artifact includes `target/adapters.tar` to preserve executable
permissions. Extract it into an empty directory and run
`bash tools/check_sdk_install.sh --verify DIRECTORY` from the checkout.
CI performs this check after downloading the upload. It checks the exact
file list and SHA256SUMS before installing both adapters offline and
round-tripping synthetic bytes through the bundled bridge.

### Install local adapters

The optional [installation check](../tools/check_sdk_install.sh) builds a
Python wheel and npm tarball from the extracted SDK. Use Python 3.10+ with
pip, setuptools and wheel already installed, and Node 24 with npm. From
the root of a fresh checkout with a single SDK check directory run

```bash
bash tools/check_sdk_install.sh target/sdk-check.*/clean target/local-sdk
cd target/local-sdk
sha256sum --check SHA256SUMS
```

With multiple builds replace the wildcard with the selected directory.
The destination must be new. The script tests both adapters offline
before copying them alongside the matching executable. Install the wheel
in your project's virtual environment and the npm archive from your project
directory, adjusting the absolute paths for your checkout.

```bash
python -m pip install --no-index /path/to/target/local-sdk/shachofen_draft-2.0.0a0-py3-none-any.whl
npm install --offline --ignore-scripts --no-audit /path/to/target/local-sdk/shachofen-draft-2.0.0-alfa.tgz
```

Use `from shachofen_draft import Shachofen, Desktop, system_store` in Python.
Node exports `shachofen` from `shachofen-draft` and `desktop` from
`shachofen-draft/desktop`. Pass the absolute path to the matching
`shachofen-bridge` executable as in the examples above. For desktop
applications provide keyring or Electron separately. These offline
packages reuse development version numbers. Use a fresh environment
per revision and keep the exact local artifacts for repeat testing.

### Publication errors and recovery

Python raises `PublicationUnknownError` when the filesystem cannot confirm
a link. Save `identifier` with `destination` privately. When `committed` is
`None`, retain the credential and original, check the destination and verify
recovery before retrying. Never assume that an existing file belongs to
this operation. The original error is available through `__cause__`.

Electron reports `CommittedCleanupError` with `committed === true`,
`destination`, `temporaryPath` and `stage` (wrapped-key, archive or plaintext).
If only the wrapped key committed, the archive step has not run. After
checking both names refer to the same file, remove the extra staging name
inside the private directory. A simultaneous operation and cleanup failure
produces an AggregateError with the original error in `cause`. Reconcile
both paths before retrying. Keep paths and identifiers out of public logs.

Native store tests start a separate Python worker for recovery on Windows,
macOS and Linux. Electron tests exercise the main-process helper with a
store double. Test the actual safeStorage backend in the target application
before deployment.
