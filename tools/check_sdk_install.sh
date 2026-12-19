#!/usr/bin/env bash
# Install only local adapter sources in a new disposable project.
set -euo pipefail
manifest=$(cd "$(dirname "$0")" && pwd)/adapter_manifest.py
verify=false
if [[ $1 == --verify ]]; then verify=true; shift; fi
src=$(cd "$1" && pwd)
if [[ -n ${2:-} ]]; then
  mkdir "$2"
  artifacts=$(cd "$2" && pwd)
fi
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"
exe=shachofen-bridge
if [[ -f $src/$exe.exe ]]; then exe+=.exe; fi
export npm_config_cache="$work/cache"
export npm_config_update_notifier=false
export PIP_DISABLE_PIP_VERSION_CHECK=1
if $verify; then
  "${PYTHON:-python3}" "$manifest" "$src"
  cp "$src"/*.whl "$src"/*.tgz "$src/$exe" .
else
  mkdir adapters
  cp "$src"/{shachofen.py,desktop.py,__init__.py,pyproject.toml,setup.cfg,package.json,shachofen.mjs,desktop.mjs} adapters/
  cp "$src/$exe" .
  "${PYTHON:-python3}" -m pip wheel --no-build-isolation --no-index --no-deps ./adapters
  npm pack ./adapters --ignore-scripts --offline --loglevel=error
fi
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
echo '{"private":true}' >package.json
npm install --ignore-scripts --offline --no-audit --no-fund ./shachofen-draft-2.0.0-alfa.tgz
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
  "${PYTHON:-python3}" "$manifest" --create "$artifacts"
  "${PYTHON:-python3}" "$manifest" "$artifacts"
fi
