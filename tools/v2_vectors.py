"""Generate draft plaintext vectors independently of Rust (stdout)."""
import struct


def crc(data):
    state = 0xffffffff
    for byte in data:
        state ^= byte
        for _ in range(8):
            state = (state >> 1) ^ (0x82f63b78 if state & 1 else 0)
    return state ^ 0xffffffff


def seal(prefix):
    return prefix + struct.pack("<I", crc(prefix + bytes(4)))


def vector(data):
    header = seal(struct.pack("<4sB3xIIQ36x", b"SCHF", 130, 65536,
                              int(bool(data)), len(data)))
    if not data:
        return header
    return header + seal(struct.pack("<IIII", 0, len(data), len(data), crc(data))) + data


if __name__ == "__main__":
    for payload in (b"", b"123456789", bytes(range(16))):
        print(vector(payload).hex())
