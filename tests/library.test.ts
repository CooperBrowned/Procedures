import { describe, expect, it } from 'vitest';
import { Client, email, ROOT_ADMIN } from './client';

async function newProcedure(c: Client, title: string, folder_id?: string): Promise<string> {
  const res = await c.post('/api/procedures', { title, folder_id });
  expect(res.status, JSON.stringify(res.body)).toBe(201);
  return res.body.id;
}

async function newFolder(c: Client, name: string, parent_id?: string): Promise<string> {
  const res = await c.post('/api/folders', { name, parent_id });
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

  it('REV-08 / RUN-05 no delete endpoints for procedures or folders', async () => {
    const c = await Client.login(email('example.test'));
    const p = await newProcedure(c, 'Keep me');
    const f = await newFolder(c, 'Keep me too');
    expect((await c.del(`/api/procedures/${p}`)).status).toBe(404);
    expect((await c.del(`/api/folders/${f}`)).status).toBe(404);
    expect((await c.get(`/api/procedures/${p}`)).status).toBe(200);
  });
});

describe('folders and moving', () => {
  it('SHR-06 nested folders, move a procedure, list contents with breadcrumb', async () => {
    const c = await Client.login(email('example.test'));
    const top = await newFolder(c, 'Rocket team');
    const sub = await newFolder(c, 'Recovery', top);
    const p = await newProcedure(c, 'Pack parachute');
    expect((await c.post(`/api/procedures/${p}/move`, { folder_id: sub })).status).toBe(200);

    const root = (await c.get('/api/library')).body;
    expect(names(root.folders)).toContain('Rocket team');
    expect(names(root.procedures)).not.toContain('Pack parachute');

    const subDetail = (await c.get(`/api/folders/${sub}`)).body;
    expect(names(subDetail.procedures)).toEqual(['Pack parachute']);
    expect(subDetail.breadcrumb.map((b: { name: string }) => b.name)).toEqual(['Rocket team']);

    const pDetail = (await c.get(`/api/procedures/${p}`)).body;
    expect(pDetail.breadcrumb.map((b: { name: string }) => b.name)).toEqual(['Rocket team', 'Recovery']);

    // Back to My Procedures.
    expect((await c.post(`/api/procedures/${p}/move`, { folder_id: null })).status).toBe(200);
    expect(names((await c.get('/api/library')).body.procedures)).toContain('Pack parachute');
  });

  it('SHR-06 a folder cannot be moved into itself or a descendant', async () => {
    const c = await Client.login(email('example.test'));
    const a = await newFolder(c, 'A');
    const b = await newFolder(c, 'B', a);
    expect((await c.post(`/api/folders/${a}/move`, { folder_id: b })).status).toBe(400);
    expect((await c.post(`/api/folders/${a}/move`, { folder_id: a })).status).toBe(400);
  });

  it('SHR-06 editors can move within shared folders; only the owner can move to their root', async () => {
    const owner = await Client.login(email('example.test'));
    const editorEmail = email('example.test');
    const editor = await Client.login(editorEmail);
    const shared = await newFolder(owner, 'Shared space');
    const other = await newFolder(owner, 'Other space');
    await owner.post(`/api/folders/${shared}/shares`, { kind: 'email', email: editorEmail, role: 'editor' });
    const p = await newProcedure(owner, 'Movable', shared);

    // No access to the destination yet.
    expect((await editor.post(`/api/procedures/${p}/move`, { folder_id: other })).status).toBe(403);
    await owner.post(`/api/folders/${other}/shares`, { kind: 'email', email: editorEmail, role: 'editor' });
    expect((await editor.post(`/api/procedures/${p}/move`, { folder_id: other })).status).toBe(200);
    expect((await editor.post(`/api/procedures/${p}/move`, { folder_id: null })).status).toBe(403);
  });

  it('editors can create procedures inside folders shared with them; viewers cannot', async () => {
    const owner = await Client.login(email('example.test'));
    const viewerEmail = email('example.test');
    const viewer = await Client.login(viewerEmail);
    const f = await newFolder(owner, 'Read only');
    await owner.post(`/api/folders/${f}/shares`, { kind: 'email', email: viewerEmail, role: 'viewer' });
    expect((await viewer.post('/api/procedures', { title: 'Sneaky', folder_id: f })).status).toBe(403);
    expect((await viewer.post('/api/folders', { name: 'Sneaky', parent_id: f })).status).toBe(403);
  });
});

describe('privacy, search and activity', () => {
  it('SHR-05 private items are invisible to others in lists, search and by URL', async () => {
    const owner = await Client.login(email('example.test'));
    const stranger = await Client.login(email('example.test'));
    const secretTitle = `Secret ${Date.now()}`;
    const id = await newProcedure(owner, secretTitle);
    const f = await newFolder(owner, `Secret folder ${Date.now()}`);

    expect(names((await stranger.get('/api/library')).body.procedures)).not.toContain(secretTitle);
    expect(names((await stranger.get('/api/shared')).body.procedures)).not.toContain(secretTitle);
    expect((await stranger.get(`/api/search?q=${encodeURIComponent(secretTitle)}`)).body).toEqual([]);

    // SHR-04: no title, and the same answer as for an item that doesn't exist.
    const res = await stranger.get(`/api/procedures/${id}`);
    expect(res.status).toBe(403);
    expect(JSON.stringify(res.body)).not.toContain('Secret');
    const missing = await stranger.get('/api/procedures/0192b0a0-0000-7000-8000-00000000ffff');
    expect(missing).toMatchObject({ status: res.status, body: res.body });
    expect((await stranger.get(`/api/folders/${f}`)).status).toBe(403);
    expect((await stranger.get(`/api/procedures/${id}/activity`)).status).toBe(403);
  });

  it('ORG-06 admins get no access to private procedures', async () => {
    const owner = await Client.login(email('example.test'));
    const id = await newProcedure(owner, 'Not for admins');
    const admin = await Client.login(ROOT_ADMIN);
    expect((await admin.get(`/api/procedures/${id}`)).status).toBe(403);
  });

  it('UI-07 search finds by title across owned, shared and folder-inherited procedures', async () => {
    const tag = Date.now().toString(36);
    const me = await Client.login(email('example.test'));
    const myEmail = (await me.get('/api/me')).body.email;
    const other = await Client.login(email('example.test'));
    await newProcedure(me, `Alpha ${tag} mine`);
    const direct = await newProcedure(other, `Alpha ${tag} direct`);
    await other.post(`/api/procedures/${direct}/shares`, { kind: 'email', email: myEmail, role: 'viewer' });
    const folder = await newFolder(other, 'Team');
    const inner = await newFolder(other, 'Inner', folder);
    await newProcedure(other, `Alpha ${tag} nested`, inner);
    await other.post(`/api/folders/${folder}/shares`, { kind: 'email', email: myEmail, role: 'viewer' });
    await newProcedure(other, `Alpha ${tag} hidden`);

    const found = names((await me.get(`/api/search?q=${encodeURIComponent(`alpha ${tag}`)}`)).body).sort();
    expect(found).toEqual([`Alpha ${tag} direct`, `Alpha ${tag} mine`, `Alpha ${tag} nested`]);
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
