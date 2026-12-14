#!/usr/bin/env bash
# Run only with disposable data. Keep both D-Bus and keyring state isolated.
set -euo pipefail
binary=${1:-target/release/examples/shachofen-bridge}
[[ -x $binary ]]
umask 077
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
export HOME=$work XDG_RUNTIME_DIR="$work/run" XDG_DATA_HOME="$work/data"
export XDG_CONFIG_HOME="$work/config" XDG_CACHE_HOME="$work/cache"
mkdir "$XDG_RUNTIME_DIR"
unset GNOME_KEYRING_CONTROL DBUS_SESSION_BUS_ADDRESS
dbus-run-session -- bash -euo pipefail -c '
  head -c 32 /dev/urandom | base64 | gnome-keyring-daemon --unlock --components=secrets
  gdbus wait --session --timeout 10 org.freedesktop.secrets
  "${PYTHON:-python3}" sdk/test_native_store.py "$1"
' test "$binary"
DBUS_SESSION_BUS_ADDRESS="unix:path=$work/unavailable" "${PYTHON:-python3}" sdk/test_native_store.py "$binary" --unavailable
