import { describe, expect, it } from 'vitest';
import { BASE, Client, email, sql } from './client';

// tests/test.env sets ALLOWED_SIGNUPS to the suite's domains plus listed@outside.test, and
// makes outside-admin@outside.test an initial admin. Nothing else at outside.test is listed.

async function testLogin(addr: string) {
  return fetch(`${BASE}/auth/test-login`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', Origin: BASE },
    body: JSON.stringify({ email: addr }),
  });
}

describe('sign-up allowlist (AUTH-09)', () => {
  it('AUTH-09 an unlisted new account is refused before anything is created, and audited', async () => {
    const stranger = email('outside.test', 'stranger');
    const res = await testLogin(stranger);
    expect(res.status).toBe(403);
    expect(res.headers.get('set-cookie')).toBeNull();
    expect(sql(`SELECT id FROM users WHERE email = '${stranger}'`)).toHaveLength(0);
    const audit = sql<{ actor_user_id: string | null }>(
      `SELECT actor_user_id FROM audit_log WHERE action = 'auth.signup_refused' AND target_type = 'email' AND target_id = '${stranger}'`,
    );
    expect(audit).toHaveLength(1);
    expect(audit[0].actor_user_id).toBeNull();
  });

  it('AUTH-09 listed emails, listed domains and initial admins get in', async () => {
    for (const addr of ['listed@outside.test', 'outside-admin@outside.test', email('example.test')]) {
      expect((await testLogin(addr)).status, addr).toBe(200);
    }
    // Exact domains only, like ORG-01.
    expect((await testLogin(email('sub.example.test'))).status).toBe(403);
  });

  it('AUTH-09 SHR-03 someone a procedure was shared with by email can sign up', async () => {
    const owner = await Client.login(email('example.test'));
    const invitee = email('outside.test', 'invitee');
    expect((await testLogin(invitee)).status).toBe(403);

    const id = (await owner.post('/api/procedures', { title: 'For an outside contractor' })).body.id;
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: invitee.toUpperCase(), role: 'viewer' });
    const guest = await Client.login(invitee);
    expect((await guest.get(`/api/procedures/${id}`)).body.role).toBe('viewer');
  });

  it('AUTH-09 removing an invite before sign-up closes the way in again', async () => {
    const owner = await Client.login(email('example.test'));
    const invitee = email('outside.test', 'withdrawn');
    const id = (await owner.post('/api/procedures', { title: 'Withdrawn invite' })).body.id;
    const grants = (await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: invitee, role: 'viewer' })).body.grants;
    expect((await owner.del(`/api/procedures/${id}/shares/${grants[0].id}`)).status).toBe(200);
    expect((await testLogin(invitee)).status).toBe(403);
  });

  it('AUTH-09 existing accounts are never locked out by the allowlist', async () => {
    // An account made before its domain was dropped from the list.
    const old = email('outside.test', 'oldtimer');
    const id = `oldtimer${Date.now().toString(36)}`;
    sql(
      `INSERT INTO users (id, google_sub, email, email_domain, display_name, is_admin, created_ms, last_login_ms) ` +
        `VALUES ('${id}', 'test:${old}', '${old}', 'outside.test', 'Old Timer', 0, 1, 1)`,
    );
    const c = await Client.login(old);
    expect((await c.get('/api/me')).body.id).toBe(id);
  });
});
