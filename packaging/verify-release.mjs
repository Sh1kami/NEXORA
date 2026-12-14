import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash, createPublicKey, generateKeyPairSync, sign, verify } from 'node:crypto';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const folder = resolve(process.argv[2] ?? 'dist');
const flag = process.argv.indexOf('--version');
const version = flag >= 0 ? process.argv[flag + 1] : JSON.parse(readFileSync(new URL('../ui/package.json', import.meta.url))).version;
assert.match(version, /^\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?$/);
const rawKey = Buffer.from(process.env.NEXORA_UPDATE_PUBLIC_KEY ?? '', 'base64');
assert.equal(rawKey.length, 32);
const key = createPublicKey({ key: { kty: 'OKP', crv: 'Ed25519', x: rawKey.toString('base64url') }, format: 'jwk' });
const hash = bytes => createHash('sha256').update(bytes).digest('hex');
const read = name => readFileSync(join(folder, name));
const manifest = read('update-manifest.json');
const sums = read('SHA256SUMS.txt');
assert.ok(verify(null, manifest, key, Buffer.from(read('update-manifest.sig').toString().trim(), 'base64')));
assert.ok(verify(null, sums, key, Buffer.from(read('SHA256SUMS.sig').toString().trim(), 'base64')));
const payload = JSON.parse(manifest);
assert.equal(payload.version, version);
assert.equal(payload.key_id, hash(rawKey));
assert.deepEqual(payload.files.map(file => file.path).sort(), ['Nexora.exe', 'update.exe']);
for (const { path, size, sha256 } of payload.files) {
    const bytes = read(path);
    assert.equal(bytes.length, size, path);
    assert.equal(hash(bytes), sha256, path);
}
const names = ['Nexora.exe', 'update.exe', 'update-recovery.exe', 'Nexora-Setup.exe',
    ...(sums.includes(Buffer.from(`NEXORA-Portable-${version}.zip`)) && ['0.5.0', '0.5.1-rc.1'].includes(version)
        ? [`NEXORA-Portable-${version}.zip`, 'NEXORA-Update.zip'] : []),
    'update-manifest.json', 'update-manifest.sig'];
assert.equal(sums.toString(), names.map(name => `${hash(read(name))}  ${name}\n`).join(''));
assert.equal(hash(read('update.exe')), hash(read('update-recovery.exe')));

if (process.argv.includes('--runtime')) {
    const engines = ['update.exe', 'update-recovery.exe'];
    function check(engine, directory, status, exit) {
        const child = spawnSync(join(folder, engine), ['--verify-package', '--package', directory], {
            encoding: 'utf8', timeout: 30000, windowsHide: true,
        });
        assert.ifError(child.error);
        assert.equal(child.status, exit, child.stdout || child.stderr);
        const result = JSON.parse(child.stdout);
        assert.equal(result.status, status, child.stdout);
        if (exit === 0) assert.equal(result.version, version);
    }
    for (const engine of engines) check(engine, folder, 'verified', 0);
    const altered = mkdtempSync(join(tmpdir(), 'nexora-foreign-signature-'));
    try {
        const foreign = generateKeyPairSync('ed25519');
        payload.key_id = hash(Buffer.from(foreign.publicKey.export({ format: 'jwk' }).x, 'base64url'));
        const bytes = Buffer.from(JSON.stringify(payload));
        writeFileSync(join(altered, 'update-manifest.json'), bytes);
        writeFileSync(join(altered, 'update-manifest.sig'), sign(null, bytes, foreign.privateKey).toString('base64'));
        for (const entry of payload.files) cpSync(join(folder, entry.path), join(altered, entry.path));
        for (const engine of engines) check(engine, altered, 'invalid_signature', 1);
    } finally {
        rmSync(altered, { recursive: true, force: true });
    }
}
console.log(`Ed25519 and SHA-256 verified for NEXORA ${version}`);
