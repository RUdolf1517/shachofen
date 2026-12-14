"""Experimental byte API for synthetic data. Use a trusted absolute binary path."""
from pathlib import Path
import subprocess

_MAX = 8 * 1024 * 1024
_WIRE = _MAX + 64 + 128 * 36


class Shachofen:
    def __init__(self, binary):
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
