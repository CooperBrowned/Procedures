import { beforeAll, describe, expect, it } from 'vitest';
import { Client, email, ROOT_ADMIN, sql } from './client';

let root: Client;

beforeAll(async () => {
  root = await Client.login(ROOT_ADMIN, 'Root Admin');
});

const orgByName = async (name: string) => ((await root.get('/api/admin/orgs')).body as any[]).find((o) => o.name === name);

describe('organizations', () => {
  it('ORG-02 fresh deploy has only UMD with umd.edu + terpmail.umd.edu', async () => {
    // Orgs other tests create are audited as org.created; everything else came from the seed.
    const orgs = sql<{ name: string }>(
      "SELECT name FROM orgs WHERE id NOT IN (SELECT target_id FROM audit_log WHERE action = 'org.created')",
    );
    expect(orgs.map((o) => o.name)).toEqual(['University of Maryland']);
    const umd = await orgByName('University of Maryland');
    expect(umd.domains).toEqual(['terpmail.umd.edu', 'umd.edu']);
  });

  it('ORG-02 users on both UMD domains are members', async () => {
    for (const domain of ['umd.edu', 'terpmail.umd.edu']) {
      const me = (await (await Client.login(email(domain))).get('/api/me')).body;
      expect(me.org_name).toBe('University of Maryland');
    }
  });

  it('ORG-01 subdomains are not matched unless listed', async () => {
    const me = (await (await Client.login(email('x.umd.edu'))).get('/api/me')).body;
    expect(me.org_id).toBeNull();
  });

  it('ORG-03 consumer domains form no org', async () => {
    const a = (await (await Client.login(email('gmail.com'))).get('/api/me')).body;
    const b = (await (await Client.login(email('gmail.com'))).get('/api/me')).body;
    expect(a.org_id).toBeNull();
    expect(b.org_id).toBeNull();
  });

  it('ORG-01 a domain cannot belong to two orgs', async () => {
    const res = await root.post('/api/admin/orgs', { name: 'Impostor', domains: ['UMD.edu'] });
    expect(res.status).toBe(409);
  });

  it('ORG-04 adding a domain moves its existing users in; removing moves them out', async () => {
    const tag = Date.now().toString(36);
    // Fixed domains (each test run has a fresh database): members sign up, so ALLOWED_SIGNUPS lists them.
    const domainA = 'acme-a.test';
    const domainB = 'acme-b.test';
    const member = await Client.login(email(domainB));
    expect((await member.get('/api/me')).body.org_id).toBeNull();

    const created = await root.post('/api/admin/orgs', { name: `Acme ${tag}`, domains: [domainA] });
    expect(created.status).toBe(201);
    const orgId = created.body.id;

    const added = await root.post(`/api/admin/orgs/${orgId}/domains`, { domain: ` @${domainB.toUpperCase()} ` });
    expect(added.status).toBe(200);
    expect(added.body.domains).toEqual([domainA, domainB]);
    expect((await member.get('/api/me')).body.org_id).toBe(orgId);

    const removed = await root.del(`/api/admin/orgs/${orgId}/domains/${domainB}`);
    expect(removed.status).toBe(200);
    expect((await member.get('/api/me')).body.org_id).toBeNull();

    // An org keeps at least one domain.
    expect((await root.del(`/api/admin/orgs/${orgId}/domains/${domainA}`)).status).toBe(409);
  });

  it('ORG-05 rename, invalid input', async () => {
    const tag = Date.now().toString(36);
    const org = (await root.post('/api/admin/orgs', { name: `Rename ${tag}`, domains: [`r${tag}.test`] })).body;
    const res = await root.patch(`/api/admin/orgs/${org.id}`, { name: `Renamed ${tag}` });
    expect(res.body.name).toBe(`Renamed ${tag}`);
    expect((await root.post('/api/admin/orgs', { name: 'No domains', domains: [] })).status).toBe(400);
    expect((await root.post('/api/admin/orgs', { name: 'Bad', domains: ['not a domain'] })).status).toBe(400);
    expect((await root.patch('/api/admin/orgs/does-not-exist', { name: 'x' })).status).toBe(404);
  });
});

describe('admins', () => {
  it('ORG-05 initial admin comes from INITIAL_ADMIN_EMAILS', async () => {
    expect((await root.get('/api/me')).body.is_admin).toBe(true);
    const normal = await Client.login(email('example.test'));
    expect((await normal.get('/api/me')).body.is_admin).toBe(false);
  });

  it('ORG-05 grant and revoke admin; deploy-config admins cannot be revoked', async () => {
    const addr = email('example.test', 'promote');
    const target = await Client.login(addr);
    const id = (await target.get('/api/me')).body.id;

    expect((await root.put(`/api/admin/users/${id}/admin`, { is_admin: true })).body.is_admin).toBe(true);
    expect((await target.get('/api/me')).body.is_admin).toBe(true);
    expect((await target.get('/api/admin/orgs')).status).toBe(200);

    expect((await root.put(`/api/admin/users/${id}/admin`, { is_admin: false })).body.is_admin).toBe(false);
    expect((await target.get('/api/admin/orgs')).status).toBe(403);

    const rootId = (await root.get('/api/me')).body.id;
    expect((await root.put(`/api/admin/users/${rootId}/admin`, { is_admin: false })).status).toBe(409);
  });

  it('user search finds by email and marks config admins', async () => {
    const res = await root.get(`/api/admin/users?q=${encodeURIComponent('root-admin')}`);
    expect(res.status).toBe(200);
    expect(res.body[0]).toMatchObject({ email: ROOT_ADMIN, is_admin: true, config_admin: true });
    // LIKE wildcards in the query are literal.
    expect((await root.get('/api/admin/users?q=%25%25%25zzz')).body).toEqual([]);
  });

  it('ORG-05 / AUD-01 admin actions are audited', async () => {
    const actions = sql<{ action: string }>("SELECT DISTINCT action FROM audit_log WHERE action LIKE 'org.%' OR action LIKE 'admin.%'").map(
      (r) => r.action,
    );
    expect(actions).toEqual(
      expect.arrayContaining(['org.created', 'org.renamed', 'org.domain_added', 'org.domain_removed', 'admin.granted', 'admin.revoked']),
    );
  });
});

describe('SEC-10 admin endpoints are admin-only', () => {
  const endpoints: [string, string, unknown?][] = [
    ['GET', '/api/admin/orgs'],
    ['POST', '/api/admin/orgs', { name: 'x', domains: ['x.test'] }],
    ['PATCH', '/api/admin/orgs/some-id', { name: 'x' }],
    ['POST', '/api/admin/orgs/some-id/domains', { domain: 'x.test' }],
    ['DELETE', '/api/admin/orgs/some-id/domains/x.test'],
    ['GET', '/api/admin/users?q='],
    ['PUT', '/api/admin/users/some-id/admin', { is_admin: true }],
  ];

  it('non-admin gets 403 on every admin endpoint', async () => {
    const normal = await Client.login(email('umd.edu'));
    for (const [method, path, body] of endpoints) {
      expect((await normal.req(method, path, body)).status, `${method} ${path}`).toBe(403);
    }
  });

  it('anonymous gets 401 on every admin endpoint', async () => {
    for (const [method, path, body] of endpoints) {
      expect((await Client.anonymous().req(method, path, body)).status, `${method} ${path}`).toBe(401);
    }
  });
});
