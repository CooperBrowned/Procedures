// HTTP client for the integration suite. Holds one user's session cookie.
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { inject } from 'vitest';

export const BASE = 'http://localhost:8799';
const ROOT = join(import.meta.dirname, '..');

/** The seeded initial admin from tests/test.env. */
export const ROOT_ADMIN = 'root-admin@example.test';

export interface Res<T = any> {
  status: number;
  body: T;
  headers: Headers;
}

export class Client {
  constructor(public cookie = '') {}

  /** Sign in through the localhost-only test route; each email is its own user. */
  /** `personal: false` signs in as a real new user would: with no personal workspace (WS-03). */
  static async login(email: string, name?: string, opts: { personal?: boolean } = {}): Promise<Client> {
    const res = await fetch(`${BASE}/auth/test-login`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Origin: BASE },
      body: JSON.stringify({ email, name, ...opts }),
    });
    if (!res.ok) throw new Error(`test-login failed: ${res.status} ${await res.text()}`);
    const setCookie = res.headers.get('set-cookie') ?? '';
    return new Client(setCookie.split(';')[0]);
  }

  static anonymous(): Client {
    return new Client();
  }

  async req<T = any>(method: string, path: string, body?: unknown, extraHeaders: Record<string, string> = {}): Promise<Res<T>> {
    const headers: Record<string, string> = { Origin: BASE, ...extraHeaders };
    if (this.cookie) headers.Cookie = this.cookie;
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    const res = await fetch(`${BASE}${path}`, {
      method,
      headers,
      body: body === undefined ? undefined : typeof body === 'string' ? body : JSON.stringify(body),
      redirect: 'manual',
    });
    const text = await res.text();
    let parsed: unknown = text;
    try {
      parsed = JSON.parse(text);
    } catch {
      // not JSON
    }
    return { status: res.status, body: parsed as T, headers: res.headers };
  }

  get = <T = any>(path: string) => this.req<T>('GET', path);
  post = <T = any>(path: string, body?: unknown) => this.req<T>('POST', path, body ?? {});
  patch = <T = any>(path: string, body: unknown) => this.req<T>('PATCH', path, body);
  put = <T = any>(path: string, body: unknown) => this.req<T>('PUT', path, body);
  del = <T = any>(path: string) => this.req<T>('DELETE', path);
}

/** SQL against the suite's local D1: assertions on audit rows, and setting up simulations (IMG-08). */
export function sql<T = Record<string, unknown>>(query: string): T[] {
  const dir = inject('persistDir');
  const wrangler = join(ROOT, 'node_modules', 'wrangler', 'bin', 'wrangler.js');
  const out = execFileSync(
    process.execPath,
    [wrangler, 'd1', 'execute', 'procedures', '--local', '--persist-to', dir, '--json', '--command', query],
    { cwd: ROOT, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] },
  );
  return JSON.parse(out)[0].results as T[];
}

/** Unique email per test run so tests don't collide on shared state. */
let n = 0;
export function email(domain: string, prefix = 'user'): string {
  return `${prefix}-${Date.now().toString(36)}-${n++}@${domain}`;
}

/** A WebSocket to the suite's server carrying this client's session (Node's undici accepts headers). */
export function socketFactory(c: Client) {
  return (url: string) =>
    new (WebSocket as unknown as new (u: string, init: { headers: Record<string, string> }) => WebSocket)(url, {
      headers: { Cookie: c.cookie, Origin: BASE },
    });
}

/** Poll `check` until it returns a truthy value or `ms` pass. */
export async function until<T>(check: () => T | Promise<T>, ms = 5_000, what = 'condition'): Promise<T> {
  const deadline = Date.now() + ms;
  for (;;) {
    const v = await check();
    if (v) return v;
    if (Date.now() > deadline) throw new Error(`timed out waiting for ${what}`);
    await new Promise((r) => setTimeout(r, 25));
  }
}

export const WS_BASE = BASE.replace(/^http/, 'ws');
