"""Run from the repository root with the bridge executable as the argument."""
from pathlib import Path
import secrets
import subprocess
import sys
import unittest

from shachofen import Shachofen

binary = Path(sys.argv.pop(1)).resolve(strict=True)
api = Shachofen(binary)
node = """
import { shachofen } from './shachofen.mjs';
import { buffer } from 'node:stream/consumers';
import assert from 'node:assert/strict';
const api = shachofen(process.argv[1]);
const input = await buffer(process.stdin);
const key = input.subarray(0, 32);
const wire = input.subarray(32);
const data = await api.open(key, wire);
wire[wire.length - 1] ^= 1;
await assert.rejects(api.open(key, wire));
await assert.rejects(api.seal(key.subarray(1), data));
process.stdout.write(await api.seal(key, data));
"""


class Interop(unittest.TestCase):
    def test_roundtrip(self):
        for size in (0, 65537, 8 * 1024 * 1024):
            with self.subTest(size=size):
                key = secrets.token_bytes(32)
                data = secrets.token_bytes(size)
                wire = api.seal(key, data)
                result = subprocess.run(
                    ["node", "--input-type=module", "-e", node, str(binary)],
                    cwd=Path(__file__).parent, input=key + wire,
                    stdout=subprocess.PIPE, timeout=100, check=True,
                )
                self.assertTrue(api.open(key, result.stdout) == data)

    def test_rejection(self):
        key = secrets.token_bytes(32)
        wire = api.seal(key, b"test")
        with self.assertRaises(RuntimeError):
            api.open(secrets.token_bytes(32), wire)
        with self.assertRaises(ValueError):
            api.seal(key, bytes(8 * 1024 * 1024 + 1))
        for frame in (b'\0\0\0\0\x02' + key + b'a',
                      b'\0\0\0\0\0' + key + b'x',
                      b'\1' + len(wire).to_bytes(4, 'big') + key + wire[:-1] + bytes([wire[-1] ^ 1])):
            result = subprocess.run([str(binary)], input=frame, capture_output=True, timeout=5)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual((result.stdout, result.stderr), (b'', b''))


if __name__ == "__main__":
    unittest.main()
