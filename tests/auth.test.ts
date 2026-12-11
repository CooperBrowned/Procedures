import { describe, expect, it } from 'vitest';
import { BASE, Client, email } from './client';

describe('sessions and profile', () => {
  // Over HTTPS the cookie is `__Host-session` and Secure (unit-tested in crates/worker/src/http.rs).
  // This suite runs on plain-HTTP localhost, where Secure is left off so Safari keeps the cookie.
  it('AUTH-06 session cookie is HttpOnly, SameSite=Lax, 30 days', async () => {
    const res = await fetch(`${BASE}/auth/test-login`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Origin: BASE },
      body: JSON.stringify({ email: email('example.test') }),
    });
    const cookie = res.headers.get('set-cookie') ?? '';
    expect(cookie).toMatch(/^session=/);
    expect(cookie).toMatch(/HttpOnly/);
    expect(cookie).not.toMatch(/Secure/);
    expect(cookie).toMatch(/SameSite=Lax/);
    expect(cookie).toMatch(/Max-Age=2592000/); // 30 days
  });

  it('unauthenticated /api/me is 401', async () => {
    expect((await Client.anonymous().get('/api/me')).status).toBe(401);
  });

  it('AUTH-07 display name editable, email is not', async () => {
    const addr = email('example.test');
    const c = await Client.login(addr, 'Before');
    expect((await c.get('/api/me')).body.display_name).toBe('Before');
    const res = await c.patch('/api/me', { display_name: '  After  ' });
    expect(res.status).toBe(200);
    expect(res.body.display_name).toBe('After');
    expect((await c.patch('/api/me', { display_name: '   ' })).status).toBe(400);
    expect((await c.patch('/api/me', { display_name: 'x', email: 'evil@umd.edu' })).status).toBe(400);
    expect((await c.get('/api/me')).body.email).toBe(addr);
  });

  it('sign-out ends the session', async () => {
    const c = await Client.login(email('example.test'));
    expect((await c.get('/api/me')).status).toBe(200);
    expect((await c.post('/auth/logout')).status).toBe(200);
    expect((await c.get('/api/me')).status).toBe(401);
  });

  it('SEC-05 cross-origin state changes are rejected', async () => {
    const c = await Client.login(email('example.test'));
    const res = await c.req('PATCH', '/api/me', { display_name: 'x' }, { Origin: 'https://evil.example' });
    expect(res.status).toBe(403);
    const noOrigin = await fetch(`${BASE}/api/me`, {
      method: 'PATCH',
      headers: { Cookie: c.cookie, 'Content-Type': 'application/json' },
      body: '{"display_name":"x"}',
    });
    expect(noOrigin.status).toBe(403);
  });

  it('SEC-02 oversized bodies are rejected before parsing', async () => {
    const c = await Client.login(email('example.test'));
    const res = await c.req('PATCH', '/api/me', JSON.stringify({ display_name: 'x'.repeat(300_000) }));
    expect(res.status).toBe(413);
  });

  it('SEC-03 security headers on API responses', async () => {
    const res = await Client.anonymous().get('/api/health');
    expect(res.headers.get('content-security-policy')).toContain("script-src 'self'");
    expect(res.headers.get('strict-transport-security')).toContain('max-age=');
    expect(res.headers.get('x-content-type-options')).toBe('nosniff');
  });

  // A missing built file must not come back as the app's page with 200: a service worker would
  // cache that as the app's code and the app would stay blank.
  it('a missing built file is a 404, an existing one is served with its type', async () => {
    const missing = await fetch(`${BASE}/assets/index-missing.js`);
    expect(missing.status).toBe(404);
    const page = await (await fetch(`${BASE}/`)).text();
    const js = page.match(/\/assets\/index-[\w-]+\.js/)?.[0];
    expect(js).toBeTruthy();
    const found = await fetch(`${BASE}${js}`);
    expect(found.status).toBe(200);
    expect(found.headers.get('content-type')).toContain('javascript');
    expect(found.headers.get('x-content-type-options')).toBe('nosniff');
    expect(found.headers.get('cache-control')).toContain('must-revalidate');
  });

  it('sign-in start hops to APP_ORIGIN host first', async () => {
    const res = await fetch('http://127.0.0.1:8799/auth/google/start?return=/settings', { redirect: 'manual' });
    expect(res.status).toBe(302);
    expect(res.headers.get('location')).toBe(`${BASE}/auth/google/start?return=/settings`);
  });

  it('sign-in start uses PKCE S256 and sets a short-lived state cookie', async () => {
    const res = await fetch(`${BASE}/auth/google/start`, { redirect: 'manual' });
    const loc = new URL(res.headers.get('location')!);
    expect(loc.host).toBe('accounts.google.com');
    expect(loc.searchParams.get('code_challenge_method')).toBe('S256');
    expect(loc.searchParams.get('nonce')).toBeTruthy();
    expect(res.headers.get('set-cookie')).toMatch(/^oauth=.*Max-Age=600/);
  });

  it('callback without the state cookie is refused', async () => {
    const res = await Client.anonymous().get('/auth/google/callback?code=x&state=y');
    expect(res.status).toBe(400);
  });
});
