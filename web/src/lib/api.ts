// Thin JSON client for the Worker API. Cookies carry the session (AUTH-06).

import { cachedGet, forgetPending } from './offline/cache';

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

// NFR-07: GETs asked for in the same moment (a page and the bars around it loading) go out as one
// /api/batch request, so the server's slow first answer after a quiet spell is waited for once.
// The server answers each as if asked on its own; if the batch itself fails, each is asked alone.
const BATCH_WAIT_MS = 10;
const BATCH_MAX = 12;
const STATUS_TEXT: Record<number, string> = { 401: 'Unauthorized', 403: 'Forbidden', 404: 'Not Found' };
type Queued = { path: string; resolve: (v: unknown) => void; reject: (e: unknown) => void };
let queue: Queued[] = [];
let flushTimer: ReturnType<typeof setTimeout> | null = null;

/** A plain GET, sent along with any others asked for within a few milliseconds. */
export function batchedGet<T>(path: string): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    queue.push({ path, resolve: resolve as (v: unknown) => void, reject });
    flushTimer ??= setTimeout(flush, BATCH_WAIT_MS);
  });
}

function flush() {
  const q = queue;
  queue = [];
  flushTimer = null;
  for (let i = 0; i < q.length; i += BATCH_MAX) void send(q.slice(i, i + BATCH_MAX));
}

function alone(item: Queued) {
  request(item.path).then(item.resolve, item.reject);
}

async function send(items: Queued[]) {
  if (items.length === 1) return alone(items[0]!);
  let res: Response;
  try {
    res = await fetch('/api/batch', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ paths: items.map((i) => i.path) }),
    });
  } catch (e) {
    // Offline: each fails as it would have alone, so each falls back to its saved copy.
    for (const i of items) i.reject(e);
    return;
  }
  const body = res.ok ? await res.json().catch(() => null) : null;
  const results: { status: number; body: unknown }[] | undefined = body?.results;
  if (!Array.isArray(results) || results.length !== items.length) {
    items.forEach(alone);
    return;
  }
  items.forEach((item, k) => {
    const r = results[k]!;
    if (r.status >= 200 && r.status < 300) item.resolve(r.body);
    else item.reject(new ApiError(r.status, (r.body as { error?: string } | null)?.error ?? STATUS_TEXT[r.status] ?? `HTTP ${r.status}`));
  });
}

/** GETs read through the device cache so the app works offline (OFF-02); writes go straight out. */
export async function api<T>(path: string, init: RequestInit = {}): Promise<T> {
  const method = (init.method ?? 'GET').toUpperCase();
  if (method === 'GET' && path.startsWith('/api/')) {
    const plain = Object.keys(init).length === 0;
    return cachedGet(path, () => (plain ? batchedGet<T>(path) : request<T>(path, init)));
  }
  if (method === 'GET') return request<T>(path, init);
  // A read after a write never shares a request made before it.
  forgetPending();
  try {
    return await request<T>(path, init);
  } finally {
    forgetPending();
  }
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

/** WS-12: what a system admin sees of a workspace — never its contents. */
export interface AdminWorkspace {
  id: string;
  name: string;
  personal: boolean;
  archived: boolean;
  members: number;
  procedures: number;
  image_bytes: number;
  created_ms: number;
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
  workspaces: () => api<AdminWorkspace[]>('/api/admin/workspaces'),
  setAdmin: (id: string, is_admin: boolean) => api<AdminUser>(`/api/admin/users/${seg(id)}/admin`, json('PUT', { is_admin })),
};

// Library (PROC-*, SHR-*)

export type Role = 'viewer' | 'editor' | 'owner';
export type Kind = 'procedure';

export interface ListItem {
  kind: Kind;
  id: string;
  name: string;
  description: string;
  owner_id: string;
  owner_name: string;
  inactive: boolean;
  updated_ms: number;
  /** PROC-03: the category it's filed under (`null`: not filed). */
  category_id: string | null;
  /** PROC-04: its number (`P00001`) and current revision (latest locked, else the draft). */
  code?: string | null;
  letter?: string | null;
}

/** A search hit says where it lives (UI-07). A workspace's own list leaves these out. */
export interface ListItem {
  workspace_name?: string | null;
  workspace_personal?: boolean;
  workspace_id?: string | null;
}

export interface Listing {
  procedures: ListItem[];
}

/** A workspace's procedures, and how many are filed under each category (`''`: not filed). */
export interface WorkspaceListing extends Listing {
  counts: Record<string, number>;
}

/** PROC-03, RUN-24 on a list: a category and those under it, or what isn't filed. */
export type CategoryQuery = string[] | 'none' | undefined;
export const categoryParam = (c: CategoryQuery) => (c === 'none' ? 'none' : c?.length ? c.join(',') : '');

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
  /** PROC-03 */
  category_id: string | null;
  /** PROC-04: `P00001` (each revision adds its letter), and numbers it had in other workspaces. */
  code: string | null;
  former_codes: string[];
  workspace: WsInfo | null;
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

const plural = (_k: Kind) => 'procedures';
const inactiveQuery = (show: boolean, sort = '') => {
  const q = new URLSearchParams();
  if (show) q.set('show_inactive', '1');
  if (sort) q.set('sort', sort);
  const s = q.toString();
  return s ? `?${s}` : '';
};

/** UI-08: the procedure lists' orders. The first is the default (sent as no `sort`). */
export const PROC_SORTS = [
  { value: 'mine', label: 'Recently edited by me' },
  { value: 'edited', label: 'Recently edited by anyone' },
  { value: 'new', label: 'Newest first' },
  { value: 'old', label: 'Oldest first' },
  { value: 'name', label: 'Name A–Z' },
  { value: 'name-desc', label: 'Name Z–A' },
] as const;

export const library = {
  root: (showInactive = false) => api<Listing>(`/api/library${inactiveQuery(showInactive)}`),
  shared: (showInactive = false, sort = '') => api<Listing>(`/api/shared${inactiveQuery(showInactive, sort)}`),
  search: (q: string, showInactive = false) =>
    api<ListItem[]>(`/api/search?q=${encodeURIComponent(q)}${showInactive ? '&show_inactive=1' : ''}`),
  procedure: (id: string) => api<ProcedureDetail>(`/api/procedures/${seg(id)}`),
  /** UI-09: I opened it, for Home's Recent on every device. Best effort: offline it's skipped. */
  viewed: (id: string) => api<{ ok: true }>(`/api/procedures/${seg(id)}/viewed`, { method: 'POST' }).catch(() => {}),
  activity: (id: string) => api<Activity[]>(`/api/procedures/${seg(id)}/activity`),
  /** Into `workspace_id` (default: the personal workspace), filed under `category_id` if given. */
  createProcedure: (title: string, description = '', workspace_id: string | null = null, category_id: string | null = null) =>
    api<{ id: string }>('/api/procedures', json('POST', { title, description, ...(workspace_id ? { workspace_id } : {}), ...(category_id ? { category_id } : {}) })),
  /** `category_id: ''` takes it out of its category (PROC-03). */
  update: (kind: Kind, id: string, changes: { name?: string; description?: string; inactive?: boolean; category_id?: string }) =>
    api<{ ok: true }>(`/api/${plural(kind)}/${seg(id)}`, json('PATCH', changes)),
  /** WS-10: to another workspace (it arrives not filed). */
  move: (kind: Kind, id: string, workspace_id: string) => api<{ ok: true }>(`/api/${plural(kind)}/${seg(id)}/move`, json('POST', { workspace_id })),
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

// Workspaces (§20)

export type WsRole = 'admin' | 'editor' | 'viewer';

/** A workspace as the signed-in user sees it; `role` is null when they aren't a member. */
export interface RecentEdits {
  procedures: { id: string; title: string; code?: string | null; letter?: string | null; ms: number }[];
  runs: { id: string; procedure_title: string; procedure_code?: string | null; letter: string; number: number | null; name: string; state: 'open' | 'completed'; ms: number }[];
  /** Procedures I opened, on any device. */
  opened: { id: string; title: string; code?: string | null; letter?: string | null; ms: number }[];
}

export interface WsInfo {
  id: string;
  name: string;
  personal: boolean;
  archived: boolean;
  role: WsRole | null;
}

export interface WorkspaceSummary extends WsInfo {
  role: WsRole;
  members: number;
  joined_ms: number;
}

export interface WorkspaceDetail extends WsInfo, WorkspaceListing {}

/** A workspace's procedure list: searched (UI-07), by category (PROC-03), in an order (UI-08). */
export interface ProcedureQuery {
  q?: string;
  category?: CategoryQuery;
  showInactive?: boolean;
  sort?: string;
}

export interface Member {
  id: string;
  user_id: string | null;
  email: string;
  name: string | null;
  role: WsRole;
  created_ms: number;
}

export interface InviteLink {
  id: string;
  role: 'editor' | 'viewer';
  expires_ms: number | null;
  max_uses: number | null;
  uses: number;
  domain: string | null;
  created_ms: number;
  revoked_ms: number | null;
  created_by_name: string | null;
}

export interface InvitePreview {
  workspace_id: string;
  workspace_name: string;
  role: 'editor' | 'viewer';
  current_role: WsRole | null;
  problem: string | null;
}

export interface Person {
  id: string;
  display_name: string;
  email: string;
}

const ws = (id: string) => `/api/workspaces/${seg(id)}`;

export const workspaces = {
  list: () => api<WorkspaceSummary[]>('/api/workspaces'),
  get: (id: string, query: ProcedureQuery = {}) => {
    const p = new URLSearchParams();
    if (query.q?.trim()) p.set('q', query.q.trim());
    if (categoryParam(query.category)) p.set('category', categoryParam(query.category));
    if (query.showInactive) p.set('show_inactive', '1');
    if (query.sort) p.set('sort', query.sort);
    const s = p.toString();
    return api<WorkspaceDetail>(`${ws(id)}${s ? `?${s}` : ''}`);
  },
  /** Drafts being written here (editors only), mine first. */
  /** UI-09: the procedures and runs I edited or worked on last here, newest first. */
  recent: (id: string) => api<RecentEdits>(`${ws(id)}/recent`),
  drafts: (id: string) =>
    api<{ procedure_id: string; title: string; letter: string; created_by: string; creator_name: string; created_ms: number }[]>(`${ws(id)}/drafts`),
  create: (name: string) => api<{ id: string }>('/api/workspaces', json('POST', { name })),
  /** WS-03: make my personal workspace (only ever on request); returns the existing one if any. */
  createPersonal: () => api<{ id: string; created: boolean }>('/api/workspaces/personal', json('POST', {})),
  update: (id: string, changes: { name?: string; archived?: boolean }) => api<{ ok: true }>(ws(id), json('PATCH', changes)),
  members: (id: string) => api<Member[]>(`${ws(id)}/members`),
  addMember: (id: string, email: string, role: 'editor' | 'viewer') => api<Member[]>(`${ws(id)}/members`, json('POST', { email, role })),
  setRole: (id: string, memberId: string, role: WsRole) => api<Member[]>(`${ws(id)}/members/${seg(memberId)}`, json('PATCH', { role })),
  removeMember: (id: string, memberId: string) => api<{ ok: true }>(`${ws(id)}/members/${seg(memberId)}`, { method: 'DELETE' }),
  people: (id: string, q = '') => api<Person[]>(`${ws(id)}/people?q=${seg(q)}`),
  invites: (id: string) => api<InviteLink[]>(`${ws(id)}/invites`),
  createInvite: (id: string, link: { role: 'editor' | 'viewer'; expires_ms?: number; max_uses?: number; domain?: string }) =>
    api<{ id: string; token: string; path: string }>(`${ws(id)}/invites`, json('POST', link)),
  revokeInvite: (id: string, linkId: string) => api<{ ok: true }>(`${ws(id)}/invites/${seg(linkId)}/revoke`, json('POST', {})),
  previewInvite: (token: string) => request<InvitePreview>(`/api/invites/${seg(token)}`),
  acceptInvite: (token: string) =>
    api<{ workspace_id: string; role: WsRole; joined: boolean }>(`/api/invites/${seg(token)}/accept`, json('POST', {})),
};

export const ROLE_LABEL: Record<WsRole, string> = { admin: 'Admin', editor: 'Editor', viewer: 'Viewer' };
export const ROLE_HELP: Record<WsRole, string> = {
  viewer: 'Can see everything in the workspace and export it, but can’t change anything.',
  editor: 'Can create and edit procedures, run them, and manage parts and stock.',
  admin: 'Everything an editor can, plus members, invite links, the part numbering scheme and archiving.',
};
