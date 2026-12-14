"""Experimental byte API for synthetic data. Use a trusted absolute binary path."""
from pathlib import Path
import subprocess
from threading import BoundedSemaphore

_MAX = 8 * 1024 * 1024
_WIRE = _MAX + 64 + 128 * 36


class BusyError(RuntimeError):
    """All bridge slots on this client are in use."""


class Shachofen:
    def __init__(self, binary, *, max_concurrent=4):
        if type(max_concurrent) is not int or max_concurrent < 1:
            raise ValueError("max_concurrent must be a positive integer")
        self._slots = BoundedSemaphore(max_concurrent)
        path = Path(binary)
        if not path.is_absolute():
            raise ValueError("absolute bridge path required")
        self._binary = path.resolve(strict=True)

    def seal(self, key: bytes, data: bytes) -> bytes:
        return self._run(0, key, data)

    def open(self, key: bytes, wire: bytes) -> bytes:
        return self._run(1, key, wire)

    def _run(self, op, key, data):
        if not isinstance(key, bytes) or len(key) != 32:
            raise ValueError("expected 32 key bytes")
        if not isinstance(data, bytes) or len(data) > (_WIRE if op else _MAX):
            raise ValueError("invalid input")
        if not self._slots.acquire(blocking=False):
            raise BusyError("shachofen busy")
        try:
            return self._invoke(op, key, data)
        finally:
            self._slots.release()

    def _invoke(self, op, key, data):
        frame = bytes([op]) + len(data).to_bytes(4, "big") + key + data
        try:
            result = subprocess.run(
                [str(self._binary)], input=frame, stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL, timeout=30, check=True,
            )
        except (OSError, subprocess.SubprocessError):
            pass
        else:
            return result.stdout
        raise RuntimeError("shachofen operation failed")
