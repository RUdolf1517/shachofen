"""Desktop worker helpers. Use only in an application-owned private directory."""
import base64
import os
from pathlib import Path
import secrets
import sys
import tempfile
from uuid import UUID, uuid4


def system_store():
    """Explicit native backend only. Never fall back to a file keyring."""
    if sys.platform == "darwin":
        from keyring.backends.macOS import Keyring
    elif sys.platform == "win32":
        from keyring.backends.Windows import WinVaultKeyring as Keyring
    elif sys.platform.startswith("linux"):
        from keyring.backends.SecretService import Keyring
    else:
        raise RuntimeError("unsupported desktop")
    return Keyring()


def publish(destination, data, cancelled):
    """The hard link is the commit point. Unsupported filesystems fail closed."""
    path = Path(destination).absolute()
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        temp = Path(out.name)
        try:
            out.write(data)
            out.flush()
            os.fsync(out.fileno())
            out.close()
            if cancelled.is_set():
                raise InterruptedError("cancelled")
            os.link(temp, path)
        finally:
            out.close()
            temp.unlink()


class Desktop:
    def __init__(self, api, store, service):
        self.api = api
        self.store = store
        self.service = service

    def encrypt(self, data, destination, cancelled):
        if cancelled.is_set():
            raise InterruptedError("cancelled")
        name = str(uuid4())
        key = secrets.token_bytes(32)
        wire = self.api.seal(key, data)
        self.store.set_password(self.service, name, base64.b64encode(key).decode("ascii"))
        # Retain the entry on ambiguous I/O failure. Never delete a potentially live key.
        if self._key(name) != key:
            raise RuntimeError("key storage failed")
        publish(destination, wire, cancelled)
        return name

    def _key(self, name):
        if str(UUID(name)) != name:
            raise ValueError("invalid credential identifier")
        encoded = self.store.get_password(self.service, name)
        if encoded is None:
            raise RuntimeError("missing credential")
        return base64.b64decode(encoded, validate=True)

    def decrypt(self, name, wire, destination, cancelled):
        if cancelled.is_set():
            raise InterruptedError("cancelled")
        publish(destination, self.api.open(self._key(name), wire), cancelled)
