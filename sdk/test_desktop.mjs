import assert from 'node:assert/strict';
import { mkdtemp, readFile, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { existsSync } from 'node:fs';
import { desktop, PublicationError } from './desktop.mjs';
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
  const failedAfterKey = (name, reason) => error => {
    assert.ok(error instanceof PublicationError);
    assert.deepEqual(error.committed, [path(name)]);
    assert.equal(error.code ?? error.name, reason);
    return true;
  };
  await assert.rejects(worker.encrypt(Buffer.from('other'), path('a'), path('orphan'), signal),
    failedAfterKey('orphan', 'EEXIST'));
  assert.deepEqual(await readFile(path('a')), wire);
  assert.equal(await readFile(path('orphan'), 'utf8'), 'dummy');

  // Abort deterministically at the first cooperative check after linking the key.
  const interrupted = new AbortController();
  const stop = interrupted.signal;
  const check = stop.throwIfAborted.bind(stop);
  stop.throwIfAborted = () => {
    if (existsSync(path('cancelled-key'))) interrupted.abort();
    check();
  };
  await assert.rejects(worker.encrypt(Buffer.from('x'), path('c'), path('cancelled-key'), stop),
    error => {
      assert.equal(error.name, 'AbortError');
      assert.deepEqual(error.committed, [path('cancelled-key')]);
      return true;
    });
  assert.equal(existsSync(path('c')), false);
  assert.equal(await readFile(path('cancelled-key'), 'utf8'), 'dummy');
  await assert.rejects(worker.encrypt(Buffer.from('x'), path('c'), path('key'), signal),
    { code: 'EEXIST', committed: [] });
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
  assert.deepEqual((await readdir(root)).sort(), ['a', 'b', 'cancelled-key', 'key', 'orphan']);
} finally {
  await rm(root, { recursive: true });
}
