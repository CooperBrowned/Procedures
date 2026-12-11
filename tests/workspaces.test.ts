import { describe, expect, it } from 'vitest';
import { Client, email, ROOT_ADMIN, sql } from './client';

async function newWorkspace(c: Client, name = 'Rocket Team'): Promise<string> {
  const res = await c.post('/api/workspaces', { name });
  expect(res.status).toBe(201);
  return res.body.id;
}

const roleOn = async (c: Client, id: string) => {
  const res = await c.get(`/api/procedures/${id}`);
  return res.status === 200 ? res.body.role : res.status;
};

async function invite(admin: Client, ws: string, body: Record<string, unknown>): Promise<string> {
  const res = await admin.post(`/api/workspaces/${ws}/invites`, body);
  expect(res.status).toBe(201);
  return res.body.token;
}

describe('workspaces (WS-01..04)', () => {
  it('WS-03 first sign-in makes no personal workspace; one is made on request', async () => {
    const admin = await Client.login(email('example.test'), 'Admin', { personal: false });
    expect((await admin.get('/api/workspaces')).body).toEqual([]);
    expect((await admin.get('/api/library')).status).toBe(404);
    expect((await admin.post('/api/procedures', { title: 'Where?' })).status).toBe(400);
    // A teammate joins through an invite link and has only the team workspace.
    const ws = (await admin.post('/api/workspaces', { name: 'Rockets' })).body.id;
    const token = await invite(admin, ws, { role: 'editor' });
    const joiner = await Client.login(email('example.test'), 'Joiner', { personal: false });
    expect((await joiner.post(`/api/invites/${token}/accept`)).status).toBe(200);
    const list = (await joiner.get('/api/workspaces')).body;
    expect(list.map((w: any) => [w.id, w.personal])).toEqual([[ws, false]]);
    // Asking for one makes it once; asking again returns the same one.
    const made = await joiner.post('/api/workspaces/personal');
    expect(made.status).toBe(201);
    const again = await joiner.post('/api/workspaces/personal');
    expect(again.status).toBe(200);
    expect(again.body).toEqual({ id: made.body.id, created: false });
    expect((await joiner.get('/api/workspaces')).body.find((w: any) => w.personal)).toMatchObject({ id: made.body.id, role: 'admin', members: 1 });
  });

  it('WS-03 a personal workspace holds My Procedures', async () => {
    const me = await Client.login(email('example.test'));
    const list = await me.get('/api/workspaces');
    expect(list.body).toHaveLength(1);
    expect(list.body[0]).toMatchObject({ personal: true, role: 'admin', members: 1 });
    const pid = (await me.post('/api/procedures', { title: 'Mine' })).body.id;
    const root = await me.get(`/api/workspaces/${list.body[0].id}`);
    expect(root.body.procedures.map((p: any) => p.id)).toContain(pid);
    expect((await me.get('/api/library')).body.procedures.map((p: any) => p.id)).toContain(pid);
    const detail = await me.get(`/api/procedures/${pid}`);
    expect(detail.body.workspace).toMatchObject({ id: list.body[0].id, personal: true });
  });

  it('WS-03 personal workspaces take no members, links or archiving', async () => {
    const me = await Client.login(email('example.test'));
    const ws = (await me.get('/api/workspaces')).body[0].id;
    expect((await me.post(`/api/workspaces/${ws}/members`, { email: email('example.test'), role: 'viewer' })).status).toBe(400);
    expect((await me.post(`/api/workspaces/${ws}/invites`, { role: 'viewer' })).status).toBe(400);
    expect((await me.patch(`/api/workspaces/${ws}`, { archived: true })).status).toBe(400);
  });

  it('WS-02/04 creator is admin; members get workspace roles on everything inside', async () => {
    const admin = await Client.login(email('umd.edu'));
    const editorEmail = email('umd.edu');
    const viewerEmail = email('umd.edu');
    const editor = await Client.login(editorEmail);
    const viewer = await Client.login(viewerEmail);
    const stranger = await Client.login(email('umd.edu'));
    const ws = await newWorkspace(admin);
    expect((await admin.get('/api/workspaces')).body.find((w: any) => w.id === ws)).toMatchObject({ role: 'admin', personal: false });

    const folder = (await admin.post('/api/folders', { name: 'Recovery', workspace_id: ws })).body.id;
    const pid = (await admin.post('/api/procedures', { title: 'Pack chute', folder_id: folder })).body.id;
    await admin.post(`/api/workspaces/${ws}/members`, { email: editorEmail, role: 'editor' });
    await admin.post(`/api/workspaces/${ws}/members`, { email: viewerEmail, role: 'viewer' });

    expect(await roleOn(editor, pid)).toBe('editor');
    expect(await roleOn(viewer, pid)).toBe('viewer');
    expect(await roleOn(stranger, pid)).toBe(403);
    expect(await roleOn(admin, pid)).toBe('owner');

    // Editors create at the root; viewers can't.
    expect((await editor.post('/api/procedures', { title: 'Torque check', workspace_id: ws })).status).toBe(201);
    expect((await viewer.post('/api/procedures', { title: 'Nope', workspace_id: ws })).status).toBe(403);
    expect((await stranger.get(`/api/workspaces/${ws}`)).status).toBe(403);

    // Members see the workspace's items in it, not in Shared with me (WS-11).
    const shared = await editor.get('/api/shared');
    expect(shared.body.procedures.map((p: any) => p.id)).not.toContain(pid);
    // Search covers workspace items (LBL-05 / UI-07).
    const found = await viewer.get(`/api/search?q=${encodeURIComponent('Pack chute')}`);
    expect(found.body.map((p: any) => p.id)).toContain(pid);
  });

  it('SHR-04 access requests reach the workspace editors and admins, not its viewers', async () => {
    const admin = await Client.login(email('umd.edu'));
    const editorEmail = email('umd.edu');
    const viewerEmail = email('umd.edu');
    const editor = await Client.login(editorEmail);
    const viewer = await Client.login(viewerEmail);
    const outsider = await Client.login(email('umd.edu'));
    const ws = await newWorkspace(admin);
    await admin.post(`/api/workspaces/${ws}/members`, { email: editorEmail, role: 'editor' });
    await admin.post(`/api/workspaces/${ws}/members`, { email: viewerEmail, role: 'viewer' });
    const pid = (await admin.post('/api/procedures', { title: 'Igniter prep', workspace_id: ws })).body.id;

    expect((await outsider.post('/api/access-requests', { resource_type: 'procedure', resource_id: pid })).status).toBe(200);
    const mine = async (c: Client) => (await c.get('/api/notices')).body.filter((n: { resource_id: string }) => n.resource_id === pid);
    expect(await mine(admin)).toHaveLength(1);
    expect(await mine(viewer)).toEqual([]);
    expect(await mine(outsider)).toEqual([]);
    const [notice] = await mine(editor);
    expect(notice).toBeDefined();
    expect((await editor.post(`/api/access-requests/${notice.id}/resolve`, { action: 'grant_viewer' })).status).toBe(200);
    expect(await roleOn(outsider, pid)).toBe('viewer');
    expect(await mine(admin)).toEqual([]);
  });

  it('WS-04 an item grant and a workspace role combine: the highest wins', async () => {
    const admin = await Client.login(email('umd.edu'));
    const vEmail = email('umd.edu');
    const v = await Client.login(vEmail);
    const ws = await newWorkspace(admin);
    const pid = (await admin.post('/api/procedures', { title: 'Mixed', workspace_id: ws })).body.id;
    await admin.post(`/api/workspaces/${ws}/members`, { email: vEmail, role: 'viewer' });
    await admin.post(`/api/procedures/${pid}/shares`, { kind: 'email', email: vEmail, role: 'editor' });
    expect(await roleOn(v, pid)).toBe('editor');
  });
});

describe('members (WS-05, WS-07, WS-08, WS-13)', () => {
  it('pending email membership activates on first sign-in', async () => {
    const admin = await Client.login(email('umd.edu'));
    const ws = await newWorkspace(admin);
    const newcomer = email('umd.edu');
    const res = await admin.post(`/api/workspaces/${ws}/members`, { email: newcomer, role: 'editor' });
    expect(res.status).toBe(200);
    expect(res.body.find((m: any) => m.email === newcomer)).toMatchObject({ user_id: null, role: 'editor' });
    const c = await Client.login(newcomer);
    expect((await c.get('/api/workspaces')).body.find((w: any) => w.id === ws)).toMatchObject({ role: 'editor' });
  });

  it('admin only by hand, to existing members; last admin stays', async () => {
    const admin = await Client.login(email('umd.edu'));
    const bEmail = email('umd.edu');
    const b = await Client.login(bEmail);
    const ws = await newWorkspace(admin);
    expect((await admin.post(`/api/workspaces/${ws}/members`, { email: bEmail, role: 'admin' })).status).toBe(400);
    const members = (await admin.post(`/api/workspaces/${ws}/members`, { email: bEmail, role: 'editor' })).body;
    const bId = members.find((m: any) => m.email === bEmail).id;
    const adminId = members.find((m: any) => m.role === 'admin').id;

    // The sole admin can't leave, be removed or be demoted.
    expect((await admin.del(`/api/workspaces/${ws}/members/${adminId}`)).status).toBe(400);
    expect((await admin.patch(`/api/workspaces/${ws}/members/${adminId}`, { role: 'editor' })).status).toBe(400);
    // Editors can't change roles.
    expect((await b.patch(`/api/workspaces/${ws}/members/${bId}`, { role: 'admin' })).status).toBe(403);

    expect((await admin.patch(`/api/workspaces/${ws}/members/${bId}`, { role: 'admin' })).status).toBe(200);
    expect((await admin.del(`/api/workspaces/${ws}/members/${adminId}`)).status).toBe(200);
    expect((await admin.get(`/api/workspaces/${ws}`)).status).toBe(403);

    const actions = sql<{ action: string }>(`SELECT action FROM audit_log WHERE target_type = 'workspace' AND target_id = '${ws}'`).map((r) => r.action);
    expect(actions).toEqual(expect.arrayContaining(['workspace.created', 'workspace.member_added', 'workspace.role_changed', 'workspace.left']));
  });

  it('WS-08 a removed member loses access on the next request', async () => {
    const admin = await Client.login(email('umd.edu'));
    const mEmail = email('umd.edu');
    const m = await Client.login(mEmail);
    const ws = await newWorkspace(admin);
    const pid = (await admin.post('/api/procedures', { title: 'Secret', workspace_id: ws })).body.id;
    const members = (await admin.post(`/api/workspaces/${ws}/members`, { email: mEmail, role: 'editor' })).body;
    expect(await roleOn(m, pid)).toBe('editor');
    await admin.del(`/api/workspaces/${ws}/members/${members.find((x: any) => x.email === mEmail).id}`);
    expect(await roleOn(m, pid)).toBe(403);
  });
});

describe('invite links (WS-06)', () => {
  it('join instantly at the link role; never admin', async () => {
    const admin = await Client.login(email('umd.edu'));
    const ws = await newWorkspace(admin);
    expect((await admin.post(`/api/workspaces/${ws}/invites`, { role: 'admin' })).status).toBe(400);
    const token = await invite(admin, ws, { role: 'editor' });
    const joiner = await Client.login(email('terpmail.umd.edu'));
    const preview = await joiner.get(`/api/invites/${token}`);
    expect(preview.body).toMatchObject({ workspace_id: ws, workspace_name: 'Rocket Team', role: 'editor', current_role: null, problem: null });
    const res = await joiner.post(`/api/invites/${token}/accept`);
    expect(res.body).toMatchObject({ workspace_id: ws, role: 'editor', joined: true });
    expect((await joiner.get('/api/workspaces')).body.find((w: any) => w.id === ws)).toMatchObject({ role: 'editor' });
    // The link list never shows tokens.
    const links = (await admin.get(`/api/workspaces/${ws}/invites`)).body;
    expect(links[0]).toMatchObject({ role: 'editor', uses: 1 });
    expect(JSON.stringify(links)).not.toContain(token);
  });

  it('domain, use limit, expiry and revocation are enforced', async () => {
    const admin = await Client.login(email('umd.edu'));
    const ws = await newWorkspace(admin);
    const domainOnly = await invite(admin, ws, { role: 'viewer', domain: '@UMD.edu' });
    const gmail = await Client.login(email('gmail.com'));
    expect((await gmail.post(`/api/invites/${domainOnly}/accept`)).status).toBe(400);
    expect((await (await Client.login(email('umd.edu'))).post(`/api/invites/${domainOnly}/accept`)).status).toBe(200);

    const once = await invite(admin, ws, { role: 'viewer', max_uses: 1 });
    expect((await (await Client.login(email('umd.edu'))).post(`/api/invites/${once}/accept`)).status).toBe(200);
    expect((await (await Client.login(email('umd.edu'))).post(`/api/invites/${once}/accept`)).status).toBe(400);

    const expired = await invite(admin, ws, { role: 'viewer', expires_ms: Date.now() - 1000 });
    expect((await (await Client.login(email('umd.edu'))).post(`/api/invites/${expired}/accept`)).status).toBe(400);

    const revokable = await invite(admin, ws, { role: 'viewer' });
    const id = (await admin.get(`/api/workspaces/${ws}/invites`)).body.find((l: any) => l.revoked_ms === null && l.max_uses === null && l.domain === null && l.expires_ms === null).id;
    await admin.post(`/api/workspaces/${ws}/invites/${id}/revoke`);
    expect((await (await Client.login(email('umd.edu'))).post(`/api/invites/${revokable}/accept`)).status).toBe(400);
  });

  it('a member is never downgraded by a lower link', async () => {
    const admin = await Client.login(email('umd.edu'));
    const ws = await newWorkspace(admin);
    const token = await invite(admin, ws, { role: 'viewer' });
    const res = await admin.post(`/api/invites/${token}/accept`);
    expect(res.body).toMatchObject({ role: 'admin', joined: false });
  });

  it('invite links do not bypass the sign-up allowlist (AUTH-09)', async () => {
    // outside.test isn't on ALLOWED_SIGNUPS, and having a link doesn't change that.
    const res = await fetch('http://localhost:8799/auth/test-login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Origin: 'http://localhost:8799' },
      body: JSON.stringify({ email: email('outside.test') }),
    });
    expect(res.status).toBe(403);
  });
});

describe('archive and moves (WS-09, WS-10)', () => {
  it('archived workspaces are read-only and can be unarchived; none can be deleted', async () => {
    const admin = await Client.login(email('umd.edu'));
    const ws = await newWorkspace(admin);
    const pid = (await admin.post('/api/procedures', { title: 'Old', workspace_id: ws })).body.id;
    expect((await admin.patch(`/api/workspaces/${ws}`, { archived: true })).status).toBe(200);
    expect(await roleOn(admin, pid)).toBe('viewer');
    expect((await admin.post('/api/procedures', { title: 'New', workspace_id: ws })).status).toBe(403);
    expect((await admin.patch(`/api/workspaces/${ws}`, { name: 'Renamed' })).status).toBe(403);
    expect((await admin.patch(`/api/workspaces/${ws}`, { archived: false })).status).toBe(200);
    expect(await roleOn(admin, pid)).toBe('owner');
    expect((await admin.del(`/api/workspaces/${ws}`)).status).toBe(404);
  });

  it('moving a folder to another workspace takes its contents along; needs editor in both', async () => {
    const admin = await Client.login(email('umd.edu'));
    const personal = (await admin.get('/api/workspaces')).body.find((w: any) => w.personal).id;
    const team = await newWorkspace(admin);
    const folder = (await admin.post('/api/folders', { name: 'Avionics' })).body.id;
    const sub = (await admin.post('/api/folders', { name: 'Bench tests', parent_id: folder })).body.id;
    const pid = (await admin.post('/api/procedures', { title: 'Continuity', folder_id: sub })).body.id;
    expect((await admin.post(`/api/folders/${folder}/move`, { folder_id: null, workspace_id: team })).status).toBe(200);
    expect((await admin.get(`/api/procedures/${pid}`)).body.workspace.id).toBe(team);
    expect((await admin.get(`/api/workspaces/${team}`)).body.folders.map((f: any) => f.id)).toContain(folder);
    expect((await admin.get(`/api/workspaces/${personal}`)).body.folders.map((f: any) => f.id)).not.toContain(folder);

    // A viewer of the team can't pull it out.
    const vEmail = email('umd.edu');
    const v = await Client.login(vEmail);
    await admin.post(`/api/workspaces/${team}/members`, { email: vEmail, role: 'viewer' });
    const vPersonal = (await v.get('/api/workspaces')).body.find((w: any) => w.personal).id;
    expect((await v.post(`/api/procedures/${pid}/move`, { folder_id: null, workspace_id: vPersonal })).status).toBe(403);
  });
});

describe('org sharing retired (WS-11)', () => {
  it('new org grants are refused with an explanation', async () => {
    const owner = await Client.login(email('umd.edu'));
    const pid = (await owner.post('/api/procedures', { title: 'Org?' })).body.id;
    const res = await owner.post(`/api/procedures/${pid}/shares`, { kind: 'org', role: 'viewer' });
    expect(res.status).toBe(400);
    expect(res.body.error ?? res.body).toMatch(/workspace/);
  });
});

describe('system admins (WS-12)', () => {
  it('see workspaces with member counts, but not their contents', async () => {
    const owner = await Client.login(email('umd.edu'));
    const ws = await newWorkspace(owner, `Audit me ${Date.now()}`);
    const pid = (await owner.post('/api/procedures', { title: 'Private stuff', workspace_id: ws })).body.id;
    const root = await Client.login(ROOT_ADMIN);
    const list = (await root.get('/api/admin/workspaces')).body;
    expect(list.find((w: any) => w.id === ws)).toMatchObject({ members: 1, procedures: 1, personal: false, image_bytes: 0 });
    expect((await root.get(`/api/workspaces/${ws}`)).status).toBe(403);
    expect(await roleOn(root, pid)).toBe(403);
    expect((await owner.get('/api/admin/workspaces')).status).toBe(403);
  });
});

describe('Home: drafts in progress', () => {
  it('lists the workspace’s drafts for its editors, theirs first; others are refused', async () => {
    const me = await Client.login(email('umd.edu'), 'Drafter');
    const ws = (await me.post('/api/workspaces', { name: 'Draft shop' })).body.id as string;
    const pid = (await me.post('/api/procedures', { title: 'Fill the tank', workspace_id: ws })).body.id as string;
    const list = (await me.get(`/api/workspaces/${ws}/drafts`)).body;
    expect(list).toEqual([expect.objectContaining({ procedure_id: pid, title: 'Fill the tank', letter: 'A', creator_name: 'Drafter' })]);
    const stranger = await Client.login(email('umd.edu'));
    expect((await stranger.get(`/api/workspaces/${ws}/drafts`)).status).toBe(403);
  });
});
