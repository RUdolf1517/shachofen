// Synthetic data only. Call from Node or an Electron main process.
import { execFile } from 'node:child_process';
import { isAbsolute } from 'node:path';

const max = 8 * 1024 * 1024;
const wire = max + 64 + 128 * 36;

export function shachofen(binary) {
  if (!isAbsolute(binary)) throw new TypeError('absolute bridge path required');

  async function run(op, key, data) {
    if (!Buffer.isBuffer(key) || key.length !== 32) throw new TypeError('expected 32 key bytes');
    if (!Buffer.isBuffer(data) || data.length > (op ? wire : max)) throw new TypeError('invalid input');
    const header = Buffer.alloc(5);
    header[0] = op;
    header.writeUInt32BE(data.length, 1);
    const frame = Buffer.concat([header, key, data]);
    try {
      return await new Promise((resolve, reject) => {
        const fail = () => reject(new Error('shachofen operation failed'));
        const child = execFile(binary, {
          encoding: 'buffer', timeout: 30000, maxBuffer: wire, windowsHide: true,
        }, (err, output) => err ? fail() : resolve(output));
        child.stdin.on('error', fail);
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
