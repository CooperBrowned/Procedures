// Revisions API client (REV-*, EDIT-17).

import { api, type Role } from '../api';
import type { RevisionContent } from './content';

export interface RevisionDetail {
  id: string;
  procedure_id: string;
  procedure_title: string;
  letter: string;
  state: 'draft' | 'locked';
  inactive: boolean;
  content_hash: string | null;
  created_ms: number;
  locked_ms: number | null;
  role: Role;
  content: RevisionContent;
  superseded_by: string | null;
}

export interface Snapshot {
  id: number;
  created_ms: number;
  user_name: string;
  reason: string;
}

const seg = encodeURIComponent;
const json = (method: string, body?: unknown): RequestInit => ({ method, body: body === undefined ? undefined : JSON.stringify(body) });

export const revisionApi = {
  get: (id: string) => api<RevisionDetail>(`/api/revisions/${seg(id)}`),
  lock: (id: string) => api<{ letter: string; hash: string }>(`/api/revisions/${seg(id)}/lock`, json('POST', {})),
  create: (procedureId: string) => api<{ id: string; letter: string }>(`/api/procedures/${seg(procedureId)}/revisions`, json('POST', {})),
  setInactive: (id: string, inactive: boolean) => api<{ ok: true }>(`/api/revisions/${seg(id)}`, json('PATCH', { inactive })),
  snapshots: (id: string) => api<Snapshot[]>(`/api/revisions/${seg(id)}/snapshots`),
  snapshot: (id: string, sid: number) => api<RevisionContent>(`/api/revisions/${seg(id)}/snapshots/${sid}`),
};
