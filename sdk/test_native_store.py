"""Opt-in native store smoke test. Use an isolated disposable OS account."""
from pathlib import Path
import os
import sys
import tempfile
from threading import Event
from uuid import uuid4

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
            Desktop(api, system_store(), service).decrypt(name, dest.read_bytes(), out, Event())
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
    test = unavailable if sys.argv[2:] == ["--unavailable"] else check
    test(Path(sys.argv[1]).resolve(strict=True))
