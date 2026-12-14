import { createHash, createPrivateKey, createPublicKey, sign, verify } from 'node:crypto';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [source = 'dist', output = 'dist/update-package'] = process.argv.slice(2);
const version = JSON.parse(readFileSync(new URL('../ui/package.json', import.meta.url))).version;
const key = createPrivateKey(process.env.NEXORA_UPDATE_SIGNING_KEY ?? '');
if (key.asymmetricKeyType !== 'ed25519') throw new Error('An Ed25519 signing key is required');
const publicKey = createPublicKey(key);
const rawKey = publicKey.export({ type: 'spki', format: 'der' }).subarray(-32);
if (rawKey.toString('base64') !== process.env.NEXORA_UPDATE_PUBLIC_KEY?.trim()) {
    throw new Error('The signing key does not match the embedded NEXORA_UPDATE_PUBLIC_KEY');
}

const hash = bytes => createHash('sha256').update(bytes).digest('hex');
function writeSignature(bytes, path) {
    const signature = sign(null, bytes, key);
    if (!verify(null, bytes, publicKey, signature)) throw new Error('Signature self-check failed');
    writeFileSync(path, `${signature.toString('base64')}\n`);
}

if (output === '--archive-signature') {
    writeSignature(readFileSync(source), `${source}.sig`);
    process.exit(0);
}

if (output === '--checksums') {
    const names = ['Nexora.exe', 'update.exe', 'update-recovery.exe', 'Nexora-Setup.exe',
        'update-manifest.json', 'update-manifest.sig'];
    const sums = Buffer.from(names.map(name => `${hash(readFileSync(join(source, name)))}  ${name}\n`).join(''));
    writeFileSync(join(source, 'SHA256SUMS.txt'), sums);
    writeSignature(sums, join(source, 'SHA256SUMS.sig'));
    process.exit(0);
}
const files = ['Nexora.exe', 'update.exe'].map(path => {
    const bytes = readFileSync(join(source, path));
    if (!bytes.length || bytes.length > 120_000_000) throw new Error(`Unsupported size for ${path}`);
    return { path, size: bytes.length, sha256: hash(bytes) };
});
const manifest = Buffer.from(JSON.stringify({
    format: 1,
    version,
    minimum_updater: '0.5.0',
    minimum_windows_build: 17763,
    architecture: 'windows-x86_64',
    max_input_schema: 20,
    output_schema: 20,
    key_id: hash(rawKey),
    files,
    obsolete: [],
}, null, 2) + '\n');
mkdirSync(output, { recursive: true });
for (const { path } of files) copyFileSync(join(source, path), join(output, path));
writeFileSync(join(output, 'update-manifest.json'), manifest);
writeSignature(manifest, join(output, 'update-manifest.sig'));
