import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

const [tag, directory = 'dist'] = process.argv.slice(2);
assert.match(tag, /^v\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?$/);
const folder = resolve(directory);
const token = process.env.GH_TOKEN;
assert.ok(token, 'GitHub release token missing');
const repository = 'Sh1kami/NEXORA';
const base = `https://api.github.com/repos/${repository}`;
const preview = tag.includes('-');
assert.ok(preview, 'Stable publication is restricted to publish-verified-stable.yml and the reviewed stable gate.');
const headers = { Authorization: `Bearer ${token}`, Accept: 'application/vnd.github+json',
    'X-GitHub-Api-Version': '2022-11-28', 'User-Agent': 'NEXORA-Signed-Release' };
const labels = {
    'Nexora-Setup.exe': 'NEXORA · Windows x64 · Setup',
    'Nexora.exe': 'NEXORA · Windows x64 · Portable',
};
const downloadLinks = '### Скачать для Windows x64\n\n' + Object.entries(labels)
    .map(([name, label]) => `- [${label}](https://github.com/${repository}/releases/download/${tag}/${name})`)
    .join('\n');

async function api(url, method = 'GET', body, content = 'application/json') {
    const response = await fetch(url, { method, body, headers: { ...headers, 'Content-Type': content },
        signal: AbortSignal.timeout(180000) });
    if (!response.ok) throw new Error(`${method} ${new URL(url).pathname}: HTTP ${response.status} ${(await response.text()).slice(0, 480)}`);
    return response.json();
}

const tags = await api(`${base}/git/ref/tags/${tag}`);
assert.equal(tags.ref, `refs/tags/${tag}`);
const all = await api(`${base}/releases?per_page=100`);
let release = all.find(item => item.tag_name === tag);
if (!release) {
    const changelog = readFileSync(new URL('../CHANGELOG.md', import.meta.url), 'utf8');
    const notes = changelog.split(/^## /m).find(entry => entry.startsWith(`${tag.slice(1)}\n`)
        || entry.startsWith(`${tag.slice(1)}\r\n`));
    assert.ok(notes, `Missing CHANGELOG.md section for ${tag}`);
    release = await api(`${base}/releases`, 'POST', JSON.stringify({ tag_name: tag, name: `NEXORA ${tag.slice(1)} · Windows x64`,
        body: downloadLinks + '\n\n' + notes.split(/\r?\n/).slice(1).join('\n').trim(), draft: true, prerelease: preview }));
}
assert.equal(release.prerelease, preview);
const names = readdirSync(folder, { withFileTypes: true }).filter(entry => entry.isFile()).map(entry => entry.name);
assert.equal(names.length, 8, 'Unexpected set of release assets');
const upload = new URL(release.upload_url.split('{')[0]);
assert.equal(upload.origin, 'https://uploads.github.com');
assert.match(upload.pathname, /^\/repos\/Sh1kami\/NEXORA\/releases\/\d+\/assets$/i);
for (const name of names) {
    const payload = readFileSync(join(folder, name));
    let item = release.assets.find(entry => entry.name === name);
    if (!item) {
        assert.ok(release.draft, 'A published release is missing an asset');
        upload.searchParams.set('name', name);
        if (labels[name]) upload.searchParams.set('label', labels[name]);
        else upload.searchParams.delete('label');
        item = await api(upload, 'POST', payload, 'application/octet-stream');
    }
    assert.equal(item.size, payload.length, name);
    const digest = `sha256:${createHash('sha256').update(payload).digest('hex')}`;
    if (item.digest) assert.equal(item.digest, digest, name);
    else {
        const response = await fetch(`${base}/releases/assets/${item.id}`, {
            headers: { ...headers, Accept: 'application/octet-stream' }, signal: AbortSignal.timeout(180000),
        });
        assert.ok(response.ok, name);
        assert.deepEqual(Buffer.from(await response.arrayBuffer()), payload, name);
    }
}
release = await api(`${base}/releases/${release.id}`);
assert.deepEqual(release.assets.map(item => item.name).sort(), names.sort());
if (release.draft) {
    release = await api(`${base}/releases/${release.id}`, 'PATCH', JSON.stringify({
        draft: false, prerelease: preview, make_latest: preview ? 'false' : 'true',
    }));
}
assert.equal(release.draft, false);
assert.equal(release.prerelease, preview);
console.log(release.html_url);
