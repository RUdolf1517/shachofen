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

export class CommittedCleanupError extends Error {
  constructor(destination, temporaryPath, stage, cause) {
    super('destination committed but temporary file cleanup failed', { cause });
    this.name = 'CommittedCleanupError';
    Object.assign(this, { committed: true, destination, temporaryPath, stage });
  }
}

async function publish(destination, data, signal, stage) {
  signal.throwIfAborted();
  const path = resolve(destination);
  const temp = join(dirname(path), randomUUID());
  const file = await open(temp, 'wx', 0o600);
  try {
    try {
      await file.writeFile(data, { signal });
      await file.sync();
    } finally {
      await file.close();
    }
    signal.throwIfAborted();
    await link(temp, path);
  } catch (primary) {
    try {
      await unlink(temp);
    } catch (cleanup) {
      const error = new AggregateError([primary, cleanup], 'publication and cleanup failed', { cause: primary });
      Object.assign(error, { stage, temporaryPath: temp, destination: path, code: primary?.code });
      throw error;
    }
    throw primary;
  }
  try {
    await unlink(temp);
  } catch (cause) {
    throw new CommittedCleanupError(path, temp, stage, cause);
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
        await publish(keyPath, wrapped, signal, 'wrapped-key');
        await publish(destination, wire, signal, 'archive');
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
          await publish(destination, data, signal, 'plaintext');
        } finally {
          data.fill(0);
        }
      } finally {
        key.fill(0);
      }
    },
  };
}
