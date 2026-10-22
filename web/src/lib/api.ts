// Thin JSON client for the Worker API. Cookies carry the session (AUTH-06).

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

export async function api<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);
  if (init.body !== undefined && !headers.has('Content-Type')) headers.set('Content-Type', 'application/json');
  const res = await fetch(path, { ...init, headers, credentials: 'same-origin' });
  const body = res.headers.get('Content-Type')?.includes('application/json') ? await res.json() : null;
  if (!res.ok) throw new ApiError(res.status, body?.error ?? res.statusText);
  return body as T;
}

export interface Me {
  id: string;
  email: string;
  display_name: string;
  org_id: string | null;
  org_name: string | null;
  is_admin: boolean;
}

export const getMe = () => api<Me>('/api/me');
export const updateMe = (display_name: string) => api<Me>('/api/me', { method: 'PATCH', body: JSON.stringify({ display_name }) });
export const logout = () => api<{ ok: true }>('/auth/logout', { method: 'POST' });

// Admin (ORG-05)

export interface Org {
  id: string;
  name: string;
  created_ms: number;
  domains: string[];
  member_count: number;
}

export interface AdminUser extends Me {
  /** Admin via deploy config; can't be revoked in the app. */
  config_admin: boolean;
}

const json = (method: string, body: unknown): RequestInit => ({ method, body: JSON.stringify(body) });
const seg = encodeURIComponent;

export const admin = {
  orgs: () => api<Org[]>('/api/admin/orgs'),
  createOrg: (name: string, domains: string[]) => api<Org>('/api/admin/orgs', json('POST', { name, domains })),
  renameOrg: (id: string, name: string) => api<Org>(`/api/admin/orgs/${seg(id)}`, json('PATCH', { name })),
  addDomain: (id: string, domain: string) => api<Org>(`/api/admin/orgs/${seg(id)}/domains`, json('POST', { domain })),
  removeDomain: (id: string, domain: string) => api<Org>(`/api/admin/orgs/${seg(id)}/domains/${seg(domain)}`, { method: 'DELETE' }),
  users: (q: string) => api<AdminUser[]>(`/api/admin/users?q=${encodeURIComponent(q)}`),
  setAdmin: (id: string, is_admin: boolean) => api<AdminUser>(`/api/admin/users/${seg(id)}/admin`, json('PUT', { is_admin })),
};

/** Sign-in is a full-page navigation to Google (AUTH-01). */
export function signInUrl(returnPath: string): string {
  return `/auth/google/start?return=${encodeURIComponent(returnPath)}`;
}
