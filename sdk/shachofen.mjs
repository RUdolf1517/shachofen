// Synthetic data only. Call from Node or an Electron main process.
import { execFile } from 'node:child_process';
import { isAbsolute } from 'node:path';

const max = 8 * 1024 * 1024;
const wire = max + 64 + 128 * 36;

export class BusyError extends Error {
  constructor() {
    super('shachofen busy');
    this.name = 'BusyError';
  }
}

export function shachofen(binary, { maxConcurrent = 4 } = {}) {
  if (!Number.isSafeInteger(maxConcurrent) || maxConcurrent < 1) {
    throw new RangeError('maxConcurrent must be a positive integer');
  }
  let active = 0;
  if (!isAbsolute(binary)) throw new TypeError('absolute bridge path required');

  async function run(op, key, data) {
    if (!Buffer.isBuffer(key) || key.length !== 32) throw new TypeError('expected 32 key bytes');
    if (!Buffer.isBuffer(data) || data.length > (op ? wire : max)) throw new TypeError('invalid input');
    if (active >= maxConcurrent) throw new BusyError();
    active++;
    try {
      return await invoke(op, key, data);
    } finally {
      active--;
    }
  }

  async function invoke(op, key, data) {
    const header = Buffer.alloc(5);
    header[0] = op;
    header.writeUInt32BE(data.length, 1);
    const frame = Buffer.concat([header, key, data]);
    try {
      return await new Promise((resolve, reject) => {
        const fail = () => reject(new Error('shachofen operation failed'));
        let writeFailed = false;
        const child = execFile(binary, {
          encoding: 'buffer', timeout: 30000, maxBuffer: wire, windowsHide: true,
        }, (err, output) => err || writeFailed ? fail() : resolve(output));
        if (!child.stdin) return; // execFile reports spawn failures through its callback.
        child.stdin.on('error', () => {
          writeFailed = true;
          child.kill();
        });
        child.stdin.end(frame);
      });
    } finally {
      frame.fill(0);
    }
  }

  return {
    seal: (key, data) => run(0, key, data),
    open: (key, data) => run(1, key, data),
  };
}
