import { createHash, randomBytes } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { BASE, Client, email } from './client';

const sha = (b: Uint8Array) => `sha256:${createHash('sha256').update(b).digest('hex')}`;

async function upload(c: Client, procedureId: string, bytes: Uint8Array, opts: { variant?: string; type?: string; hash?: string; metadata?: object } = {}) {
  const variant = opts.variant ?? 'compressed';
  const url = `${BASE}/api/images?procedure_id=${procedureId}&variant=${variant}&sha256=${encodeURIComponent(opts.hash ?? sha(bytes))}&width=10&height=10`;
  const headers: Record<string, string> = { Cookie: c.cookie, Origin: BASE, 'Content-Type': opts.type ?? 'image/jpeg' };
  if (opts.metadata) headers['X-Image-Metadata'] = Buffer.from(JSON.stringify(opts.metadata)).toString('base64url');
  const res = await fetch(url, { method: 'POST', headers, body: bytes });
  return { status: res.status, body: await res.json().catch(() => null) };
}

describe('images', () => {
  it('IMG-06/07 upload, dedupe, and serve only to people with access', async () => {
    const owner = await Client.login(email('example.test'));
    const stranger = await Client.login(email('example.test'));
    const procedureId = (await owner.post('/api/procedures', { title: 'With photos' })).body.id;
    const bytes = new Uint8Array(randomBytes(4096));
    const first = await upload(owner, procedureId, bytes, { metadata: { make: 'TestCam', gps: { lat: 38.98, lon: -76.94 } } });
    expect(first.status, JSON.stringify(first.body)).toBe(201);
    expect((await upload(owner, procedureId, bytes)).body.existing).toBe(true);

    const res = await fetch(`${BASE}/api/images/${encodeURIComponent(sha(bytes))}`, { headers: { Cookie: owner.cookie } });
    expect(res.status).toBe(200);
    expect(res.headers.get('content-type')).toBe('image/jpeg');
    expect(res.headers.get('x-content-type-options')).toBe('nosniff');
    expect(new Uint8Array(await res.arrayBuffer())).toEqual(bytes);

    // IMG-05a metadata is kept and returned.
    const meta = (await owner.get(`/api/images/${encodeURIComponent(sha(bytes))}/metadata`)).body;
    expect(JSON.parse(meta.metadata_json)).toMatchObject({ make: 'TestCam' });

    expect((await stranger.get(`/api/images/${encodeURIComponent(sha(bytes))}`)).status).toBe(404);
    expect((await Client.anonymous().get(`/api/images/${encodeURIComponent(sha(bytes))}`)).status).toBe(401);
  });

  it('IMG-06 a hash that doesn’t match the bytes is rejected', async () => {
    const owner = await Client.login(email('example.test'));
    const procedureId = (await owner.post('/api/procedures', { title: 'Hash check' })).body.id;
    const res = await upload(owner, procedureId, new Uint8Array(randomBytes(512)), { hash: sha(new Uint8Array([1, 2, 3])) });
    expect(res.status).toBe(400);
  });

  it('IMG-03 / SEC-07 types and sizes are enforced', async () => {
    const owner = await Client.login(email('example.test'));
    const procedureId = (await owner.post('/api/procedures', { title: 'Types' })).body.id;
    expect((await upload(owner, procedureId, new Uint8Array(100), { type: 'image/svg+xml', variant: 'full' })).status).toBe(415);
    expect((await upload(owner, procedureId, new Uint8Array(100), { type: 'image/png', variant: 'compressed' })).status).toBe(415);
    expect((await upload(owner, procedureId, new Uint8Array(100), { type: 'image/x-canon-cr2', variant: 'full' })).status).toBe(415);
    expect((await upload(owner, procedureId, new Uint8Array(2 * 1024 * 1024), { variant: 'thumb' })).status).toBe(413);
    expect((await upload(owner, procedureId, new Uint8Array(100), { type: 'image/png', variant: 'full' })).status).toBe(201);
  });

  it('only editors can upload', async () => {
    const owner = await Client.login(email('example.test'));
    const viewerEmail = email('example.test');
    const viewer = await Client.login(viewerEmail);
    const procedureId = (await owner.post('/api/procedures', { title: 'Viewer upload' })).body.id;
    await owner.post(`/api/procedures/${procedureId}/shares`, { kind: 'email', email: viewerEmail, role: 'viewer' });
    expect((await upload(viewer, procedureId, new Uint8Array(randomBytes(64)))).status).toBe(403);
  });

  it('IMG-08 storage meter is visible to everyone', async () => {
    const c = await Client.login(email('example.test'));
    const m = (await c.get('/api/storage')).body;
    expect(m.cap_bytes).toBe(10 * 1024 ** 3);
    expect(m.used_bytes).toBeGreaterThanOrEqual(0);
    expect(m.full).toBe(false);
  });
});
