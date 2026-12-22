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


class PublicationUnknownError(OSError):
    """The link may have succeeded. Reconcile the destination before retrying."""

    committed = None

    def __init__(self, destination, identifier):
        super().__init__("destination publication uncertain")
        self.destination = destination
        self.identifier = identifier


class CommittedCleanupError(OSError):
    """The destination exists. Retain the identifier and clean up the private copy."""

    committed = True

    def __init__(self, temporary_path, identifier):
        super().__init__("destination committed but temporary file cleanup failed")
        self.temporary_path = temporary_path
        self.identifier = identifier


def publish(destination, data, cancelled, *, before_commit=None, rollback=None, identifier=None):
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
            if before_commit is not None:
                before_commit()
            if cancelled.is_set():
                if rollback is not None:
                    rollback()
                raise InterruptedError("cancelled")
            try:
                os.link(temp, path)
            except FileExistsError:
                if rollback is not None:
                    rollback()
                raise
            except OSError as error:
                raise PublicationUnknownError(path, identifier) from error
        except BaseException as original:
            try:
                out.close()
                temp.unlink()
            except OSError as cleanup:
                if hasattr(original, "add_note"):  # Python 3.11+
                    original.add_note(f"Temporary file cleanup also failed: {cleanup}")
            raise
        try:
            temp.unlink()
        except OSError as cleanup:
            raise CommittedCleanupError(temp, identifier) from cleanup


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

        def remove():
            self.store.delete_password(self.service, name)

        def save():
            self.store.set_password(self.service, name, base64.b64encode(key).decode("ascii"))
            if self._key(name) != key:
                raise RuntimeError("key storage failed")

        # Keep the new credential on ambiguous I/O failures after a link attempt.
        publish(destination, wire, cancelled, before_commit=save, rollback=remove,
                identifier=name)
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
