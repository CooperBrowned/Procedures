// Thin JSON client for the Worker API. Cookies carry the session (AUTH-06).

import { cachedGet } from './offline/cache';

export class ApiError extends Error {
  constructor(
    public status: number,
    message: string,
  ) {
    super(message);
  }
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);
  if (init.body !== undefined && !headers.has('Content-Type')) headers.set('Content-Type', 'application/json');
  const res = await fetch(path, { ...init, headers, credentials: 'same-origin' });
  const body = res.headers.get('Content-Type')?.includes('application/json') ? await res.json() : null;
  if (!res.ok) throw new ApiError(res.status, body?.error ?? res.statusText);
  return body as T;
}

/** GETs read through the device cache so the app works offline (OFF-02); writes go straight out. */
export async function api<T>(path: string, init: RequestInit = {}): Promise<T> {
  const method = (init.method ?? 'GET').toUpperCase();
  if (method !== 'GET' || !path.startsWith('/api/')) return request<T>(path, init);
  return cachedGet(path, () => request<T>(path, init));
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

export interface QuotaMetric {
  key: string;
  label: string;
  used: number | null;
  limit: number;
  period: 'day' | 'total';
  unit: string;
  source: 'cloudflare' | 'local';
  error: string | null;
}

export const admin = {
  quota: () => api<{ date: string; configured: boolean; metrics: QuotaMetric[] }>('/api/admin/quota'),
  orgs: () => api<Org[]>('/api/admin/orgs'),
  createOrg: (name: string, domains: string[]) => api<Org>('/api/admin/orgs', json('POST', { name, domains })),
  renameOrg: (id: string, name: string) => api<Org>(`/api/admin/orgs/${seg(id)}`, json('PATCH', { name })),
  addDomain: (id: string, domain: string) => api<Org>(`/api/admin/orgs/${seg(id)}/domains`, json('POST', { domain })),
  removeDomain: (id: string, domain: string) => api<Org>(`/api/admin/orgs/${seg(id)}/domains/${seg(domain)}`, { method: 'DELETE' }),
  users: (q: string) => api<AdminUser[]>(`/api/admin/users?q=${encodeURIComponent(q)}`),
  setAdmin: (id: string, is_admin: boolean) => api<AdminUser>(`/api/admin/users/${seg(id)}/admin`, json('PUT', { is_admin })),
};

// Library (PROC-*, SHR-*)

export type Role = 'viewer' | 'editor' | 'owner';
export type Kind = 'procedure' | 'folder';

export interface ListItem {
  kind: Kind;
  id: string;
  name: string;
  description: string;
  owner_id: string;
  owner_name: string;
  inactive: boolean;
  updated_ms: number;
}

export interface Listing {
  folders: ListItem[];
  procedures: ListItem[];
}

export interface Crumb {
  id: string;
  name: string;
}

export interface FolderDetail extends Listing {
  id: string;
  name: string;
  owner_id: string;
  owner_name: string;
  inactive: boolean;
  role: Role;
  breadcrumb: Crumb[];
}

export interface RevisionSummary {
  id: string;
  letter: string;
  state: 'draft' | 'locked';
  inactive: boolean;
  created_ms: number;
  locked_ms: number | null;
  content_hash: string | null;
}

export interface ProcedureDetail {
  id: string;
  title: string;
  description: string;
  owner_id: string;
  owner_name: string;
  inactive: boolean;
  created_ms: number;
  updated_ms: number;
  role: Role;
  folder_id: string | null;
  breadcrumb: Crumb[];
  revisions: RevisionSummary[];
}

export interface ShareEntry {
  id: string;
  kind: 'user' | 'email' | 'org' | 'everyone';
  subject_id: string;
  label: string;
  detail: string;
  role: 'viewer' | 'editor';
}

export interface Shares {
  owner: { id: string; display_name: string; email: string };
  owner_org: { id: string; name: string } | null;
  grants: ShareEntry[];
}

export type NewShare =
  | { kind: 'email'; email: string; role: 'viewer' | 'editor' }
  | { kind: 'org'; role: 'viewer' | 'editor' }
  | { kind: 'everyone' };

export interface Notice {
  id: string;
  resource_type: Kind;
  resource_id: string;
  title: string;
  requester_name: string;
  requester_email: string;
  created_ms: number;
}

export interface Activity {
  id: number;
  ts_ms: number;
  actor_name: string | null;
  action: string;
  target_type: string;
  target_id: string;
  details_json: string;
}

const plural = (k: Kind) => (k === 'procedure' ? 'procedures' : 'folders');
const inactiveQuery = (show: boolean) => (show ? '?show_inactive=1' : '');

export const library = {
  root: (showInactive = false) => api<Listing>(`/api/library${inactiveQuery(showInactive)}`),
  shared: (showInactive = false) => api<Listing>(`/api/shared${inactiveQuery(showInactive)}`),
  search: (q: string, showInactive = false) =>
    api<ListItem[]>(`/api/search?q=${encodeURIComponent(q)}${showInactive ? '&show_inactive=1' : ''}`),
  folder: (id: string, showInactive = false) => api<FolderDetail>(`/api/folders/${seg(id)}${inactiveQuery(showInactive)}`),
  procedure: (id: string) => api<ProcedureDetail>(`/api/procedures/${seg(id)}`),
  activity: (id: string) => api<Activity[]>(`/api/procedures/${seg(id)}/activity`),
  createProcedure: (title: string, folder_id: string | null, description = '') =>
    api<{ id: string }>('/api/procedures', json('POST', { title, description, folder_id })),
  createFolder: (name: string, parent_id: string | null) => api<{ id: string }>('/api/folders', json('POST', { name, parent_id })),
  update: (kind: Kind, id: string, changes: { name?: string; description?: string; inactive?: boolean }) =>
    api<{ ok: true }>(`/api/${plural(kind)}/${seg(id)}`, json('PATCH', changes)),
  move: (kind: Kind, id: string, folder_id: string | null) => api<{ ok: true }>(`/api/${plural(kind)}/${seg(id)}/move`, json('POST', { folder_id })),
};

export const sharing = {
  list: (kind: Kind, id: string) => api<Shares>(`/api/${plural(kind)}/${seg(id)}/shares`),
  add: (kind: Kind, id: string, share: NewShare) => api<Shares>(`/api/${plural(kind)}/${seg(id)}/shares`, json('POST', share)),
  remove: (kind: Kind, id: string, grantId: string) => api<Shares>(`/api/${plural(kind)}/${seg(id)}/shares/${seg(grantId)}`, { method: 'DELETE' }),
  transfer: (kind: Kind, id: string, email: string) => api<Shares>(`/api/${plural(kind)}/${seg(id)}/owner`, json('POST', { email })),
  requestAccess: (kind: Kind, id: string) =>
    api<{ status: 'requested' | 'has_access' }>('/api/access-requests', json('POST', { resource_type: kind, resource_id: id })),
  notices: () => api<Notice[]>('/api/notices'),
  resolve: (id: string, action: 'grant_viewer' | 'grant_editor' | 'dismiss') =>
    api<{ ok: true }>(`/api/access-requests/${seg(id)}/resolve`, json('POST', { action })),
};

/** True when the server says the item is missing or private (SHR-04). */
export const isNoAccess = (e: unknown) => e instanceof ApiError && e.status === 403 && e.message === 'no_access';

/** Sign-in is a full-page navigation to Google (AUTH-01). */
export function signInUrl(returnPath: string): string {
  return `/auth/google/start?return=${encodeURIComponent(returnPath)}`;
}
