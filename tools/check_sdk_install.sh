#!/usr/bin/env bash
# Install only local adapter sources in a new disposable project.
set -euo pipefail
src=$(cd "$1" && pwd)
if [[ -n ${2:-} ]]; then
  mkdir "$2"
  artifacts=$(cd "$2" && pwd)
fi
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"
mkdir adapters
cp "$src"/{shachofen.py,desktop.py,__init__.py,pyproject.toml,setup.cfg,package.json,shachofen.mjs,desktop.mjs} adapters/
exe=shachofen-bridge
if [[ -f $src/$exe.exe ]]; then exe+=.exe; fi
cp "$src/$exe" .
export PIP_DISABLE_PIP_VERSION_CHECK=1
"${PYTHON:-python3}" -m pip wheel --no-build-isolation --no-index --no-deps ./adapters
"${PYTHON:-python3}" -m pip install --no-index --no-deps --target lib ./shachofen_draft-*.whl
"${PYTHON:-python3}" -I - "$exe" <<'PY'
from pathlib import Path
import secrets, sys
sys.path.insert(0, str(Path("lib").resolve()))
from shachofen_draft import Desktop, Shachofen, system_store
api = Shachofen(Path(sys.argv[1]).resolve())
key = secrets.token_bytes(32)
if api.open(key, api.seal(key, b"example")) != b"example":
    raise RuntimeError("installed Python adapter failed")
PY
export npm_config_cache="$work/cache"
export npm_config_update_notifier=false
npm pack ./adapters --ignore-scripts --offline --loglevel=error
echo '{"private":true}' >package.json
npm install --ignore-scripts --offline --no-audit --no-fund ./shachofen-draft-0.0.0-draft.tgz
node --input-type=module - "$exe" <<'JS'
import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { resolve } from 'node:path';
import { shachofen } from 'shachofen-draft';
import { desktop } from 'shachofen-draft/desktop';
const api = shachofen(resolve(process.argv[2]));
const key = randomBytes(32);
const input = Buffer.from('example');
assert.deepEqual(await api.open(key, await api.seal(key, input)), input);
assert.equal(typeof desktop, 'function');
JS
if [[ -n ${artifacts:-} ]]; then
  cp ./shachofen_draft-*.whl ./shachofen-draft-*.tgz "$exe" "$artifacts/"
  cd "$artifacts"
  "${PYTHON:-python3}" - <<'PY'
from pathlib import Path
import hashlib
files = sorted(Path(".").iterdir())
Path("SHA256SUMS").write_bytes("".join(
    f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n" for p in files
).encode("ascii"))
PY
fi
