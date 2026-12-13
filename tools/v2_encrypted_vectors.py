"""Public synthetic inputs only. Requires cryptography >= 44 with Argon2id."""
import struct
import sys
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.kdf.hkdf import HKDF

from cryptography.hazmat.primitives.ciphers.aead import AESGCM, ChaCha20Poly1305
from cryptography.hazmat.primitives.kdf.argon2 import Argon2id
from v2_vectors import crc, seal


def vector(suite, password, data, salt=bytes(range(28))):
    key = bytes(range(32))
    if password:
        key = Argon2id(salt=salt[:16], length=32, iterations=3, lanes=1,
                       memory_cost=65536).derive(b"example")
    info = b"Shachofen/v2/file-key" + bytes([0x87, 1, suite, password])
    key = HKDF(algorithm=hashes.SHA256(), length=32, salt=salt, info=info).derive(key)
    cipher = (ChaCha20Poly1305 if suite == 1 else AESGCM)(key)
    count = max(1, (len(data) + 4095) // 4096)
    global_header = seal(struct.pack("<4sBBBBIIQ8x28s", b"SCHF", 0x87, 1, suite,
                                     password, 4096, count, len(data), salt))
    wire = bytearray(global_header)
    for index in range(count):
        chunk = data[index * 4096:(index + 1) * 4096]
        prefix = struct.pack("<III", index, len(chunk), len(chunk))
        encrypted = cipher.encrypt(index.to_bytes(12, "little"), chunk,
                                   global_header + prefix + bytes(8))
        wire += seal(prefix + struct.pack("<I", crc(encrypted[:-16]))) + encrypted
    return wire


def archive_vector(profile):
    """One data record, optionally a partial 2+1 group with a zero second slot."""
    parity = profile in (0x88, 0x8A)
    compressed = profile in (0x89, 0x8A)
    flags = 1 + 2 * parity + 4 * compressed
    # Fixed single-segment Zstd frame for the empty string.
    data = bytes(8) + bytes.fromhex("28b52ffd2000010000") if compressed else b"example"
    salt = bytes([profile]) * 28
    context = bytes([profile, flags, 1, 0])
    header = seal(b"SCHF" + context + struct.pack(
        "<IIQII", 4096, 1, len(data), 2 if parity else 0, int(parity)) + salt)
    key = HKDF(algorithm=hashes.SHA256(), length=32, salt=salt,
               info=b"Shachofen/v2/file-key" + context).derive(bytes(range(32)))
    prefix = struct.pack("<III", 0, len(data), len(data))
    encrypted = ChaCha20Poly1305(key).encrypt(bytes(12), data, header + prefix + bytes(8))
    record = seal(prefix + struct.pack("<I", crc(encrypted[:-16]))) + encrypted
    fields = [header, record]
    if parity:
        # Systematic row [3, 2] over GF(256). Only the first slot contributes.
        shard = bytes(x ^ (x << 1) ^ (0x11d if x & 128 else 0) for x in record)
        size = 4096 + 36
        check = crc(shard.ljust(size, b"\0"))
        fields.append(seal(struct.pack("<IIII", 1, size, size, check)) + shard)
    return " ".join(field.hex() for field in fields)


if sys.argv[1:] == ["--archives"]:
    for profile in (0x88, 0x89, 0x8A):
        print(archive_vector(profile))
elif sys.argv[1:] == ["--tags"]:
    # Full first record, then a short final record at index one.
    for suite in (1, 2):
        wire = vector(suite, False, bytes([42]) * 4113, bytes([255]) * 28)
        end = 64 + 20 + 4096 + 16
        print((wire[end - 16:end] + wire[-16:]).hex())
else:
    for case in [(1, False, b"", bytes([42]) * 28), (1, False, b"example"), (2, False, b"example"),
                 (1, True, b"example")]:
        print(vector(*case).hex())
