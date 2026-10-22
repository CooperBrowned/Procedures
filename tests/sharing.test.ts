import { describe, expect, it } from 'vitest';
import { Client, email, ROOT_ADMIN } from './client';

async function newProcedure(c: Client, title: string, folder_id?: string): Promise<string> {
  const res = await c.post('/api/procedures', { title, folder_id });
  expect(res.status).toBe(201);
  return res.body.id;
}

async function newFolder(c: Client, name: string, parent_id?: string): Promise<string> {
  const res = await c.post('/api/folders', { name, parent_id });
  expect(res.status).toBe(201);
  return res.body.id;
}

const roleOn = async (c: Client, id: string) => {
  const res = await c.get(`/api/procedures/${id}`);
  return res.status === 200 ? res.body.role : res.status;
};

describe('share modes (SHR-02)', () => {
  it('share with a person by email at viewer, then upgrade to editor', async () => {
    const owner = await Client.login(email('example.test'));
    const friendEmail = email('example.test');
    const friend = await Client.login(friendEmail);
    const id = await newProcedure(owner, 'Shared by email');

    const res = await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: friendEmail.toUpperCase(), role: 'viewer' });
    expect(res.status).toBe(200);
    expect(res.body.grants).toMatchObject([{ kind: 'user', role: 'viewer', detail: friendEmail }]);
    expect(await roleOn(friend, id)).toBe('viewer');

    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: friendEmail, role: 'editor' });
    expect(await roleOn(friend, id)).toBe('editor');
    expect((await owner.get(`/api/procedures/${id}/shares`)).body.grants).toHaveLength(1);
  });

  it('share with the owner’s org at a chosen role; outsiders get nothing', async () => {
    const owner = await Client.login(email('umd.edu'));
    const colleague = await Client.login(email('terpmail.umd.edu'));
    const outsider = await Client.login(email('gmail.com'));
    const id = await newProcedure(owner, 'Team checklist');
    const res = await owner.post(`/api/procedures/${id}/shares`, { kind: 'org', role: 'editor' });
    expect(res.body.grants[0]).toMatchObject({ kind: 'org', label: 'University of Maryland', role: 'editor' });
    expect(await roleOn(colleague, id)).toBe('editor');
    expect(await roleOn(outsider, id)).toBe(403);
  });

  it('ORG-03 share-with-org is unavailable when the owner is in no org', async () => {
    const owner = await Client.login(email('gmail.com'));
    const id = await newProcedure(owner, 'No org');
    expect((await owner.get(`/api/procedures/${id}/shares`)).body.owner_org).toBeNull();
    expect((await owner.post(`/api/procedures/${id}/shares`, { kind: 'org', role: 'viewer' })).status).toBe(400);
  });

  it('share with everyone is view-only for any signed-in stranger, and stays out of their lists', async () => {
    const owner = await Client.login(email('example.test'));
    const stranger = await Client.login(email('gmail.com'));
    const title = `Public ${Date.now()}`;
    const id = await newProcedure(owner, title);
    const res = await owner.post(`/api/procedures/${id}/shares`, { kind: 'everyone' });
    expect(res.body.grants[0]).toMatchObject({ kind: 'everyone', role: 'viewer' });
    expect(await roleOn(stranger, id)).toBe('viewer');
    expect((await stranger.patch(`/api/procedures/${id}`, { name: 'hacked' })).status).toBe(403);
    expect((await Client.anonymous().get(`/api/procedures/${id}`)).status).toBe(401);
    // Link sharing: not pushed into Shared with me or search.
    expect((await stranger.get('/api/shared')).body.procedures.map((p: { name: string }) => p.name)).not.toContain(title);
    expect((await stranger.get(`/api/search?q=${encodeURIComponent(title)}`)).body).toEqual([]);
  });

  it('roles above editor cannot be granted, and the owner cannot be added', async () => {
    const owner = await Client.login(email('example.test'));
    const ownerEmail = (await owner.get('/api/me')).body.email;
    const id = await newProcedure(owner, 'Roles');
    expect((await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: email('example.test'), role: 'owner' })).status).toBe(400);
    expect((await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: ownerEmail, role: 'viewer' })).status).toBe(409);
    expect((await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: 'not-an-email', role: 'viewer' })).status).toBe(400);
  });
});

describe('access rules', () => {
  it('SHR-01 folder grants reach nested procedures; highest role wins across paths', async () => {
    const owner = await Client.login(email('example.test'));
    const memberEmail = email('example.test');
    const member = await Client.login(memberEmail);
    const top = await newFolder(owner, 'Top');
    const sub = await newFolder(owner, 'Sub', top);
    const id = await newProcedure(owner, 'Deep', sub);
    expect(await roleOn(member, id)).toBe(403);

    await owner.post(`/api/folders/${top}/shares`, { kind: 'email', email: memberEmail, role: 'viewer' });
    expect(await roleOn(member, id)).toBe('viewer');
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: memberEmail, role: 'editor' });
    expect(await roleOn(member, id)).toBe('editor');
  });

  it('SHR-03 sharing with an email that has no account activates on first sign-in', async () => {
    const owner = await Client.login(email('example.test'));
    const futureEmail = email('example.test', 'future');
    const id = await newProcedure(owner, 'For a newcomer');
    const res = await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: futureEmail, role: 'editor' });
    expect(res.body.grants[0]).toMatchObject({ kind: 'email', subject_id: futureEmail });

    const newcomer = await Client.login(futureEmail);
    expect(await roleOn(newcomer, id)).toBe('editor');
    expect((await owner.get(`/api/procedures/${id}/shares`)).body.grants[0]).toMatchObject({ kind: 'user', role: 'editor' });
  });

  it('SHR-07 shared items appear in Shared with me', async () => {
    const owner = await Client.login(email('example.test'));
    const friendEmail = email('example.test');
    const friend = await Client.login(friendEmail);
    const id = await newProcedure(owner, 'Shared proc');
    const f = await newFolder(owner, 'Shared folder');
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: friendEmail, role: 'viewer' });
    await owner.post(`/api/folders/${f}/shares`, { kind: 'email', email: friendEmail, role: 'viewer' });
    const shared = (await friend.get('/api/shared')).body;
    expect(shared.procedures.map((p: { id: string }) => p.id)).toContain(id);
    expect(shared.folders.map((p: { id: string }) => p.id)).toContain(f);
  });

  it('SHR-08 revoking access takes effect immediately', async () => {
    const owner = await Client.login(email('example.test'));
    const friendEmail = email('example.test');
    const friend = await Client.login(friendEmail);
    const id = await newProcedure(owner, 'Revocable');
    const grant = (await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: friendEmail, role: 'editor' })).body.grants[0];
    expect(await roleOn(friend, id)).toBe('editor');
    expect((await owner.del(`/api/procedures/${id}/shares/${grant.id}`)).status).toBe(200);
    expect(await roleOn(friend, id)).toBe(403);
  });

  it('ORG-04 org grants follow membership when an admin removes a domain', async () => {
    const tag = Date.now().toString(36);
    const admin = await Client.login(ROOT_ADMIN);
    const org = (await admin.post('/api/admin/orgs', { name: `Club ${tag}`, domains: [`c${tag}.test`, `d${tag}.test`] })).body;
    const owner = await Client.login(email(`c${tag}.test`));
    const member = await Client.login(email(`d${tag}.test`));
    const id = await newProcedure(owner, 'Club procedure');
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'org', role: 'viewer' });
    expect(await roleOn(member, id)).toBe('viewer');
    await admin.del(`/api/admin/orgs/${org.id}/domains/d${tag}.test`);
    expect(await roleOn(member, id)).toBe(403);
  });

  it('viewers cannot see or change sharing, rename, or mark inactive', async () => {
    const owner = await Client.login(email('example.test'));
    const viewerEmail = email('example.test');
    const viewer = await Client.login(viewerEmail);
    const id = await newProcedure(owner, 'Look only');
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: viewerEmail, role: 'viewer' });
    expect((await viewer.get(`/api/procedures/${id}/shares`)).status).toBe(403);
    expect((await viewer.post(`/api/procedures/${id}/shares`, { kind: 'everyone' })).status).toBe(403);
    expect((await viewer.patch(`/api/procedures/${id}`, { name: 'x' })).status).toBe(403);
    expect((await viewer.patch(`/api/procedures/${id}`, { inactive: true })).status).toBe(403);
  });

  it('SHR-09 every sharing change is audited', async () => {
    const owner = await Client.login(email('example.test'));
    const id = await newProcedure(owner, 'Audit sharing');
    const g = (await owner.post(`/api/procedures/${id}/shares`, { kind: 'everyone' })).body.grants[0];
    await owner.del(`/api/procedures/${id}/shares/${g.id}`);
    const actions = (await owner.get(`/api/procedures/${id}/activity`)).body.map((a: { action: string }) => a.action);
    expect(actions).toEqual(expect.arrayContaining(['share.granted', 'share.revoked']));
  });
});

describe('ownership', () => {
  it('owner transfers ownership; previous owner keeps editor access', async () => {
    const owner = await Client.login(email('example.test'));
    const nextEmail = email('example.test');
    const next = await Client.login(nextEmail);
    const id = await newProcedure(owner, 'Handover');
    const res = await owner.post(`/api/procedures/${id}/owner`, { email: nextEmail });
    expect(res.status).toBe(200);
    expect(res.body.owner.email).toBe(nextEmail);
    expect(await roleOn(next, id)).toBe('owner');
    expect(await roleOn(owner, id)).toBe('editor');
    // Editors can't transfer.
    expect((await owner.post(`/api/procedures/${id}/owner`, { email: nextEmail })).status).toBe(403);
    // Unknown users can't receive ownership.
    expect((await next.post(`/api/procedures/${id}/owner`, { email: email('example.test') })).status).toBe(400);
  });
});

describe('request access (SHR-04)', () => {
  it('requester gets the same answer for private and missing items; owner sees and grants', async () => {
    const owner = await Client.login(email('example.test'));
    const requester = await Client.login(email('example.test'));
    const id = await newProcedure(owner, 'Please let me in');

    const real = await requester.post('/api/access-requests', { resource_type: 'procedure', resource_id: id });
    const fake = await requester.post('/api/access-requests', { resource_type: 'procedure', resource_id: '0192b0a0-0000-7000-8000-0000000fffff' });
    expect(real).toMatchObject({ status: 200, body: { status: 'requested' } });
    expect(fake).toMatchObject({ status: real.status, body: real.body });
    // Asking twice doesn't create a second notice.
    await requester.post('/api/access-requests', { resource_type: 'procedure', resource_id: id });

    const notices = (await owner.get('/api/notices')).body.filter((n: { resource_id: string }) => n.resource_id === id);
    expect(notices).toHaveLength(1);
    expect(notices[0].title).toBe('Please let me in');

    expect((await requester.post(`/api/access-requests/${notices[0].id}/resolve`, { action: 'grant_viewer' })).status).toBe(403);
    expect((await owner.post(`/api/access-requests/${notices[0].id}/resolve`, { action: 'grant_viewer' })).status).toBe(200);
    expect(await roleOn(requester, id)).toBe('viewer');
    expect((await owner.get('/api/notices')).body.filter((n: { resource_id: string }) => n.resource_id === id)).toEqual([]);
  });

  it('requesting something you can already open says so', async () => {
    const owner = await Client.login(email('example.test'));
    const id = await newProcedure(owner, 'Mine already');
    expect((await owner.post('/api/access-requests', { resource_type: 'procedure', resource_id: id })).body.status).toBe('has_access');
  });
});
