import assert from 'node:assert/strict';
import { mkdtemp, readFile, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { desktop } from './desktop.mjs';
import { shachofen } from './shachofen.mjs';

const root = await mkdtemp(join(tmpdir(), 'demo-'));
const path = name => join(root, name);
const controller = new AbortController();
const { signal } = controller;
// In-memory test double. No key bytes in the file.
let value;
const store = {
  isEncryptionAvailable: () => true,
  getSelectedStorageBackend: () => 'gnome_libsecret',
  encryptString: text => { value = text; return Buffer.from('dummy'); },
  decryptString: wrapped => { assert.equal(wrapped.toString(), 'dummy'); return value; },
};
const worker = desktop(shachofen(resolve(process.argv[2])), store);
try {
  await worker.encrypt(Buffer.from('demo'), path('a'), path('key'), signal);
  const wire = await readFile(path('a'));
  const wrapped = await readFile(path('key'));
  const recover = () => worker.decrypt(wire, wrapped, path('b'), signal);
  await recover();
  await assert.rejects(recover(), { code: 'EEXIST' });
  assert.equal(await readFile(path('b'), 'utf8'), 'demo');
  await assert.rejects(worker.encrypt(Buffer.from('test'), path('c'), path('c'), signal), /distinct/);
  const broken = desktop(shachofen(resolve(process.argv[2])), {
    ...store, encryptString: () => Buffer.from('dummy'), decryptString: () => '',
  });
  await assert.rejects(broken.encrypt(Buffer.from('test'), path('c'), path('d'), signal), /storage failed/);
  if (process.platform === 'linux') {
    store.getSelectedStorageBackend = () => 'basic_text';
    await assert.rejects(recover(), /unavailable/);
  }
  store.isEncryptionAvailable = () => false;
  await assert.rejects(recover(), /unavailable/);
  controller.abort();
  await assert.rejects(recover(), { name: 'AbortError' });
  assert.deepEqual((await readdir(root)).sort(), ['a', 'b', 'key']);
} finally {
  await rm(root, { recursive: true });
}

// Simulate cleanup failures after link, collision and cancellation.
const fs = (await import('node:fs/promises')).default;
const { syncBuiltinESMExports } = await import('node:module');
const { unlink, link } = fs;
const dir = await mkdtemp(join(tmpdir(), 'cleanup-'));
const dest = join(dir, 'out');
const cleanup = new Error('cleanup');
const fake = desktop({ open: async () => Buffer.from('ok') }, {
  isEncryptionAvailable: () => true,
  getSelectedStorageBackend: () => 'gnome_libsecret',
  decryptString: () => Buffer.alloc(32).toString('base64'),
});
const attempt = () => fake.decrypt(null, null, dest, new AbortController().signal);
try {
  fs.unlink = async () => { throw cleanup; };
  syncBuiltinESMExports();
  await assert.rejects(attempt(), e => e.committed && e.stage === 'plaintext' &&
    e.destination === dest && e.cause === cleanup && !!e.temporaryPath);
  assert.equal(await readFile(dest, 'utf8'), 'ok');
  await assert.rejects(attempt(), e => e.cause.code === 'EEXIST' && e.errors[1] === cleanup);
  fs.link = async () => { throw new DOMException('cancelled', 'AbortError'); };
  syncBuiltinESMExports();
  await assert.rejects(attempt(), e => e.cause.name === 'AbortError' && e.errors[1] === cleanup);
} finally {
  Object.assign(fs, { unlink, link });
  syncBuiltinESMExports();
  await rm(dir, { recursive: true });
}
