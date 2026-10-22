// IMG-08: simulated by a placeholder row in the images table (the real cap is 10 GB), which is set
// back to 0 bytes at the end so the rest of the suite can still upload.

import { createHash, randomBytes } from 'node:crypto';
import { afterAll, describe, expect, it } from 'vitest';
import { BASE, Client, email, sql } from './client';

const FAKE = `sha256:${'f'.repeat(56)}0000cafe`;
const upload = async (c: Client, procedureId: string) => {
  const bytes = new Uint8Array(randomBytes(2048));
  const sha = `sha256:${createHash('sha256').update(bytes).digest('hex')}`;
  const res = await fetch(`${BASE}/api/images?procedure_id=${procedureId}&variant=compressed&sha256=${sha}&width=4&height=4`, {
    method: 'POST',
    headers: { Cookie: c.cookie, Origin: BASE, 'Content-Type': 'image/jpeg' },
    body: bytes,
  });
  return { status: res.status, body: await res.json().catch(() => null) };
};

describe('IMG-08 storage meter', () => {
  afterAll(() => {
    sql(`UPDATE images SET bytes = 0 WHERE sha256 = '${FAKE}'`);
  });

  it('img_08_warns_at_90_and_blocks_uploads_at_98_percent_while_the_rest_works', async () => {
    const me = await Client.login(email('example.test', 'storage'), 'Storage');
    const userId = (await me.get('/api/me')).body.id;
    const procedureId = (await me.post('/api/procedures', { title: 'Photos' })).body.id;

    const start = (await me.get('/api/storage')).body;
    expect(start).toMatchObject({ warn: false, full: false });
    const cap = start.cap_bytes as number;
    sql(
      `INSERT INTO images (sha256, variant, mime, bytes, width, height, metadata_json, uploaded_by, uploaded_ms)
       VALUES ('${FAKE}', 'compressed', 'image/jpeg', 0, NULL, NULL, NULL, '${userId}', ${Date.now()})`,
    );
    /** Make total usage `target` bytes, whatever real uploads have added so far. */
    const fillTo = async (target: number) => {
      const fake = Number(sql<{ bytes: number }>(`SELECT bytes FROM images WHERE sha256 = '${FAKE}'`)[0]!.bytes);
      const real = (await me.get('/api/storage')).body.used_bytes - fake;
      sql(`UPDATE images SET bytes = ${target - real} WHERE sha256 = '${FAKE}'`);
    };

    await fillTo(Math.ceil(cap * 0.91));
    expect((await me.get('/api/storage')).body).toMatchObject({ warn: true, full: false });
    expect((await upload(me, procedureId)).status).toBe(201);

    // An upload that would cross 98% is refused, and the change of state is audited (AUD-01).
    await fillTo(Math.ceil(cap * 0.98) - 1000);
    expect((await upload(me, procedureId)).status).toBe(507);

    await fillTo(Math.ceil(cap * 0.985));
    expect((await me.get('/api/storage')).body).toMatchObject({ warn: true, full: true });
    const blocked = await upload(me, procedureId);
    expect(blocked.status).toBe(507);
    expect(blocked.body.error).toBe('storage_full');

    // Everything else keeps working.
    expect((await me.post('/api/procedures', { title: 'Still works' })).status).toBe(201);
    const audit = sql<{ action: string }>(`SELECT action FROM audit_log WHERE action LIKE 'storage.%'`).map((a) => a.action);
    expect(audit).toContain('storage.full');
  });
});
