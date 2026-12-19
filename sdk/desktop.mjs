// Electron main process only. The caller supplies Electron's safeStorage after app readiness.
import { randomBytes, randomUUID } from 'node:crypto';
import { link, open, unlink } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';

function checkStore(store) {
  if (!store.isEncryptionAvailable() ||
      (process.platform === 'linux' &&
       !['gnome_libsecret', 'kwallet', 'kwallet5', 'kwallet6'].includes(store.getSelectedStorageBackend()))) {
    throw new Error('system storage unavailable');
  }
}

// Include only links confirmed by this operation. An existing destination
// may belong to another writer and is never removed during recovery.
export class PublicationError extends Error {
  constructor(cause, committed, temporaryPath) {
    super('desktop publication failed', { cause });
    this.name = cause?.name === 'AbortError' ? 'AbortError' : 'PublicationError';
    this.code = cause?.code;
    this.committed = Object.freeze([...committed]);
    this.temporaryPath = temporaryPath;
  }
}

async function publish(destination, data, signal, committed) {
  signal.throwIfAborted();
  const path = resolve(destination);
  const temp = join(dirname(path), randomUUID());
  const file = await open(temp, 'wx', 0o600);
  let failure;
  try {
    try {
      await file.writeFile(data, { signal });
      await file.sync();
    } finally {
      await file.close();
    }
    signal.throwIfAborted();
    await link(temp, path);
    committed.push(path);
  } catch (cause) {
    failure = new PublicationError(cause, committed);
  }
  try {
    await unlink(temp);
  } catch (cleanup) {
    if (failure) {
      failure.temporaryPath = temp;
      throw failure;
    }
    throw new PublicationError(cleanup, committed, temp);
  }
  if (failure) throw failure;
}

async function publishAll(files, signal) {
  const committed = [];
  try {
    for (const [path, data] of files) await publish(path, data, signal, committed);
  } catch (cause) {
    if (cause instanceof PublicationError) throw cause;
    throw new PublicationError(cause, committed);
  }
}

export function desktop(api, store) {
  return {
    async encrypt(data, destination, keyPath, signal) {
      signal.throwIfAborted();
      checkStore(store);
      if (resolve(destination) === resolve(keyPath)) throw new Error('distinct paths required');
      const key = randomBytes(32);
      try {
        const wire = await api.seal(key, data);
        checkStore(store);
        const wrapped = store.encryptString(key.toString('base64'));
        const verified = Buffer.from(store.decryptString(wrapped), 'base64');
        try {
          if (!verified.equals(key)) throw new Error('key storage failed');
        } finally {
          verified.fill(0);
        }
        await publishAll([[keyPath, wrapped], [destination, wire]], signal);
      } finally {
        key.fill(0);
      }
    },
    async decrypt(wire, wrapped, destination, signal) {
      signal.throwIfAborted();
      checkStore(store);
      const key = Buffer.from(store.decryptString(wrapped), 'base64');
      try {
        const data = await api.open(key, wire);
        try {
          await publishAll([[destination, data]], signal);
        } finally {
          data.fill(0);
        }
      } finally {
        key.fill(0);
      }
    },
  };
}
