import { describe, expect, it } from 'vitest';
import { Client, email, ROOT_ADMIN } from './client';

async function newProcedure(c: Client, title: string): Promise<string> {
  const res = await c.post('/api/procedures', { title });
  expect(res.status, JSON.stringify(res.body)).toBe(201);
  return res.body.id;
}

const names = (items: { name: string }[]) => items.map((i) => i.name);

describe('procedures', () => {
  it('PROC-01 create → Rev A draft, in My Procedures', async () => {
    const c = await Client.login(email('example.test'));
    const id = await newProcedure(c, '  Ejection Charge Prep ');
    const p = (await c.get(`/api/procedures/${id}`)).body;
    expect(p.title).toBe('Ejection Charge Prep');
    expect(p.role).toBe('owner');
    expect(p.revisions).toHaveLength(1);
    expect(p.revisions[0]).toMatchObject({ letter: 'A', state: 'draft', inactive: false });
    expect(names((await c.get('/api/library')).body.procedures)).toContain('Ejection Charge Prep');
  });

  it('PROC-01 validates title and description', async () => {
    const c = await Client.login(email('example.test'));
    expect((await c.post('/api/procedures', { title: '   ' })).status).toBe(400);
    expect((await c.post('/api/procedures', { title: 'x'.repeat(201) })).status).toBe(400);
    expect((await c.post('/api/procedures', { title: 'ok', description: 'd'.repeat(2001) })).status).toBe(400);
  });

  it('PROC-02 inactive hidden by default, visible with filter and by URL; reactivate', async () => {
    const c = await Client.login(email('example.test'));
    const id = await newProcedure(c, 'Retired checklist');
    expect((await c.patch(`/api/procedures/${id}`, { inactive: true })).status).toBe(200);
    expect(names((await c.get('/api/library')).body.procedures)).not.toContain('Retired checklist');
    expect(names((await c.get('/api/library?show_inactive=1')).body.procedures)).toContain('Retired checklist');
    expect(names((await c.get('/api/search?q=Retired')).body)).toEqual([]);
    expect(names((await c.get('/api/search?q=Retired&show_inactive=1')).body)).toEqual(['Retired checklist']);
    expect((await c.get(`/api/procedures/${id}`)).body.inactive).toBe(true);
    await c.patch(`/api/procedures/${id}`, { inactive: false });
    expect(names((await c.get('/api/library')).body.procedures)).toContain('Retired checklist');
  });

  it('REV-08 / RUN-05 no delete endpoint for procedures', async () => {
    const c = await Client.login(email('example.test'));
    const p = await newProcedure(c, 'Keep me');
    expect((await c.del(`/api/procedures/${p}`)).status).toBe(404);
    expect((await c.get(`/api/procedures/${p}`)).status).toBe(200);
  });

  it('SHR-06 (amended v0.3) folders are retired: none can be made, read or moved', async () => {
    const c = await Client.login(email('example.test'));
    const p = await newProcedure(c, 'No folders');
    expect((await c.post('/api/folders', { name: 'Old habit' })).status).toBe(404);
    expect((await c.get('/api/folders/0192b0a0-0000-7000-8000-00000000ffff')).status).toBe(404);
    expect((await c.post(`/api/procedures/${p}/move`, { folder_id: null })).status).toBe(400);
    expect((await c.post('/api/procedures', { title: 'x', folder_id: 'f' })).status).toBe(400);
    expect((await c.get('/api/library')).body.folders).toBeUndefined();
  });
});

describe('privacy, search and activity', () => {
  it('SHR-05 private items are invisible to others in lists, search and by URL', async () => {
    const owner = await Client.login(email('example.test'));
    const stranger = await Client.login(email('example.test'));
    const secretTitle = `Secret ${Date.now()}`;
    const id = await newProcedure(owner, secretTitle);

    expect(names((await stranger.get('/api/library')).body.procedures)).not.toContain(secretTitle);
    expect(names((await stranger.get('/api/shared')).body.procedures)).not.toContain(secretTitle);
    expect((await stranger.get(`/api/search?q=${encodeURIComponent(secretTitle)}`)).body).toEqual([]);

    // SHR-04: no title, and the same answer as for an item that doesn't exist.
    const res = await stranger.get(`/api/procedures/${id}`);
    expect(res.status).toBe(403);
    expect(JSON.stringify(res.body)).not.toContain('Secret');
    const missing = await stranger.get('/api/procedures/0192b0a0-0000-7000-8000-00000000ffff');
    expect(missing).toMatchObject({ status: res.status, body: res.body });
    expect((await stranger.get(`/api/procedures/${id}/activity`)).status).toBe(403);
  });

  it('ORG-06 admins get no access to private procedures', async () => {
    const owner = await Client.login(email('example.test'));
    const id = await newProcedure(owner, 'Not for admins');
    const admin = await Client.login(ROOT_ADMIN);
    expect((await admin.get(`/api/procedures/${id}`)).status).toBe(403);
  });

  it('UI-07 search finds by title across owned and shared procedures', async () => {
    const tag = Date.now().toString(36);
    const me = await Client.login(email('example.test'));
    const myEmail = (await me.get('/api/me')).body.email;
    const other = await Client.login(email('example.test'));
    await newProcedure(me, `Alpha ${tag} mine`);
    const direct = await newProcedure(other, `Alpha ${tag} direct`);
    await other.post(`/api/procedures/${direct}/shares`, { kind: 'email', email: myEmail, role: 'viewer' });
    await newProcedure(other, `Alpha ${tag} hidden`);

    const found = names((await me.get(`/api/search?q=${encodeURIComponent(`alpha ${tag}`)}`)).body).sort();
    expect(found).toEqual([`Alpha ${tag} direct`, `Alpha ${tag} mine`]);
    // LIKE wildcards are literal.
    expect((await me.get('/api/search?q=%25')).body.every((p: { name: string }) => p.name.includes('%'))).toBe(true);
  });

  it('AUD-02 activity view lists the procedure’s audit entries to viewers', async () => {
    const owner = await Client.login(email('example.test'));
    const viewerEmail = email('example.test');
    const viewer = await Client.login(viewerEmail);
    const id = await newProcedure(owner, 'Audited');
    await owner.patch(`/api/procedures/${id}`, { name: 'Audited v2' });
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: viewerEmail, role: 'viewer' });
    const res = await viewer.get(`/api/procedures/${id}/activity`);
    expect(res.status).toBe(200);
    const actions = res.body.map((a: { action: string }) => a.action);
    expect(actions).toEqual(expect.arrayContaining(['procedure.created', 'revision.created', 'procedure.renamed', 'share.granted']));
  });
});
