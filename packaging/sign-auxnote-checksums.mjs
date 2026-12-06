import { createPrivateKey, sign } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { basename } from 'node:path';

const [keyPath, manifestPath, ...extra] = process.argv.slice(2);
if (!keyPath || !manifestPath || extra.length || basename(manifestPath) !== 'checksums.txt') {
  process.stderr.write('Usage: node sign-auxnote-checksums.mjs <external Ed25519 PEM key> <checksums.txt>\n');
  process.exitCode = 1;
} else {
  try {
    const key = createPrivateKey(await readFile(keyPath));
    if (key.asymmetricKeyType !== 'ed25519') throw new Error('Expected an Ed25519 private key.');
    const signature = sign(null, await readFile(manifestPath), key);
    if (signature.length !== 64) throw new Error('Unexpected signature size.');
    await writeFile(manifestPath + '.sig', signature, { flag: 'wx' });
    process.stdout.write('Wrote checksums.txt.sig. Verify the signed candidate before you publish it.\n');
  } catch (error) {
    process.stderr.write('Could not sign the update manifest: ' + error.message + '\n');
    process.exitCode = 1;
  }
}
