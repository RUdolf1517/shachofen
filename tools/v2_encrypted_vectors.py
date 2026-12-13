"""Public synthetic inputs only. Requires cryptography >= 44 with Argon2id."""
import struct

from cryptography.hazmat.primitives.ciphers.aead import AESGCM, ChaCha20Poly1305
from cryptography.hazmat.primitives.kdf.argon2 import Argon2id
from v2_vectors import crc, seal


def vector(suite, password, data):
    salt = bytes(range(16)) if password else bytes(16)
    nonce = bytes(range(16, 28))
    key = bytes(range(32))
    if password:
        key = Argon2id(salt=salt, length=32, iterations=3, lanes=1,
                       memory_cost=65536).derive(b"example")
    cipher = (ChaCha20Poly1305 if suite == 1 else AESGCM)(key)
    global_header = seal(struct.pack("<4sBBBBIIQ8x16s12s", b"SCHF", 131, 1, suite,
                                     password, 4096, 1, len(data), salt, nonce))
    prefix = struct.pack("<III", 0, len(data), len(data))
    encrypted = cipher.encrypt(nonce, data, global_header + prefix + bytes(8))
    record = seal(prefix + struct.pack("<I", crc(encrypted[:-16])))
    return global_header + record + encrypted


for case in [(1, False, b""), (1, False, b"example"), (2, False, b"example"),
             (1, True, b"example")]:
    print(vector(*case).hex())
