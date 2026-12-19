"""Opt-in native store smoke test. Use an isolated disposable OS account."""
from pathlib import Path
import os
import sys
import subprocess
import tempfile
from threading import Event
from uuid import uuid4
from unittest.mock import patch

from desktop import Desktop, system_store
from shachofen import Shachofen


def check(binary):
    service = f"org.shachofen.test.{uuid4()}"
    api = Shachofen(binary)
    store = system_store()
    with tempfile.TemporaryDirectory() as root:
        dest = Path(root, "encrypted")
        out = Path(root, "recovered")
        payload = os.urandom(65537)
        name = Desktop(api, store, service).encrypt(payload, dest, Event())
        try:
            wire = dest.read_bytes()
            # Exercise both rollback paths with a real provider and synthetic keys.
            for cancel in (False, True):
                stop = Event()
                next_id = uuid4()
                def save(namespace, identifier, value):
                    store.set_password(namespace, identifier, value)
                    if cancel:
                        stop.set()

                backend = system_store()
                expected = InterruptedError if cancel else FileExistsError
                with patch("desktop.uuid4", return_value=next_id), patch.object(backend, "set_password", save):
                    try:
                        Desktop(api, backend, service).encrypt(b"collision", dest, stop)
                    except expected:
                        pass
                    else:
                        raise RuntimeError("expected cancellation or collision")
                if store.get_password(service, str(next_id)) is not None:
                    store.delete_password(service, str(next_id))
                    raise RuntimeError("rollback retained a credential")
                if dest.read_bytes() != wire or set(Path(root).iterdir()) != {dest}:
                    raise RuntimeError("failed publication changed files")
            # A new interpreter receives the identifier, never the key or plaintext.
            subprocess.run([sys.executable, str(Path(__file__).resolve()), str(binary),
                            "--recover", service, str(dest), str(out)],
                           input=name, text=True, check=True, timeout=60)
            if out.read_bytes() != payload:
                raise RuntimeError("native round trip failed")
            if os.name == "posix" and any(p.stat().st_mode & 0o077 for p in (dest, out)):
                raise RuntimeError("unexpected file permissions")
        finally:
            store.delete_password(service, name)
        if store.get_password(service, name) is not None:
            raise RuntimeError("test credential still present")
    print(type(store).__module__, "passed")


def unavailable(binary):
    from keyring.errors import KeyringError
    from secretstorage.exceptions import SecretServiceNotAvailableException

    api = Shachofen(binary)
    with tempfile.TemporaryDirectory() as root:
        try:
            Desktop(api, system_store(), f"org.shachofen.test.{uuid4()}").encrypt(
                b"demo", Path(root, "encrypted"), Event())
        except (KeyringError, SecretServiceNotAvailableException, FileNotFoundError):
            if list(Path(root).iterdir()):
                raise RuntimeError("unexpected file after service failure")
        else:
            raise RuntimeError("service should be unavailable")
    print("Unavailable service rejected")


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve(strict=True)
    if sys.argv[2:3] == ["--recover"]:
        service, src, dst = sys.argv[3:]
        Desktop(Shachofen(binary), system_store(), service).decrypt(
            sys.stdin.read(), Path(src).read_bytes(), Path(dst), Event())
    elif sys.argv[2:] == ["--unavailable"]:
        unavailable(binary)
    else:
        check(binary)
