// Runs API client (RUN-*, HIST-*).

import { api, type Role } from '../api';
import type { NodeDef, RevisionContent } from '../editor/content';
import type { Hlc } from '../ids';
import type { EventDraft, ImageAttachment, Label, StoredEvent } from './events';

export interface RunSummary {
  id: string;
  procedure_id: string;
  revision_id: string;
  letter: string;
  procedure_title: string;
  name: string;
  /** RUN-03a: 1, 2, 3… within the procedure; null until a run started offline has synced. */
  number: number | null;
  state: 'open' | 'completed';
  inactive: boolean;
  created_by: string;
  creator_name: string;
  created_ms: number;
  deadline_ms: number | null;
  deadline_tz: string | null;
  completed_ms: number | null;
  progress_total: number;
  progress_completed: number;
  progress_skipped: number;
  issue_count: number;
  updated_ms: number;
}

export type NodeStatus =
  | { status: 'unresolved' }
  | { status: 'completed'; by: string; hlc: Hlc }
  | { status: 'skipped'; by: string; hlc: Hlc; reason: string };

export interface Attachment {
  id: string;
  image: ImageAttachment;
  by: string;
}

export interface VerificationState {
  checked: boolean;
  number: string | null;
  text: string;
  images: Attachment[];
  last_event: string | null;
}

export interface Comment {
  id: string;
  node_id: string;
  by: string;
  versions: string[];
  images: ImageAttachment[];
  hidden: boolean;
}

export type Issue =
  | { kind: 'out_of_range'; node_id: string; verification_id: string; value: string }
  | { kind: 'skipped'; node_id: string }
  | { kind: 'discrepancy'; node_id: string };

export type Remaining =
  | { kind: 'unresolved'; node_id: string }
  | { kind: 'missing_verification'; node_id: string; verification_id: string }
  | { kind: 'unresolved_substep'; node_id: string; substep_id: string };

export interface RunState {
  name: string;
  deadline: { utc_ms: number; tz: string } | null;
  assignees: string[];
  inactive: boolean;
  completion: { event_id: string; by: string; hlc: Hlc } | null;
  nodes: Record<string, NodeStatus>;
  verifications: Record<string, VerificationState>;
  comments: Record<string, Comment>;
  labels: Record<string, Label[]>;
  post_completion: string[];
}

export interface RunPayload {
  run_id: string;
  procedure_id: string;
  revision_id: string;
  content_hash: string;
  content: RevisionContent;
  state: RunState;
  progress: { total: number; completed: number; skipped: number };
  issues: Issue[];
  remaining: Remaining[];
  event_count: number;
  head_hash: string;
}

export interface RunDetail {
  run: RunPayload;
  role: Role;
  summary: RunSummary;
}

export interface History {
  events: StoredEvent[];
  labels: Record<string, Label[]>;
  chain: { ok: true; head: string } | { ok: false; broken_at: number };
}

export interface OrgUser {
  id: string;
  display_name: string;
  email: string;
}

export interface EventResult {
  id: string;
  status: 'accepted' | 'rejected' | 'duplicate' | 'invalid';
  reason?: string;
}

export interface RunFilters {
  revision?: string;
  state?: 'open' | 'completed' | '';
  assignee?: string;
  issues?: boolean;
  showInactive?: boolean;
}

const seg = encodeURIComponent;

export const runsApi = {
  create: (event: EventDraft) => api<{ id: string }>('/api/runs', { method: 'POST', body: JSON.stringify({ event }) }),
  get: (id: string) => api<RunDetail>(`/api/runs/${seg(id)}`),
  history: (id: string) => api<History>(`/api/runs/${seg(id)}/events`),
  submit: (id: string, events: EventDraft[]) =>
    api<{ results: EventResult[] }>(`/api/runs/${seg(id)}/events`, { method: 'POST', body: JSON.stringify({ events }) }),
  list: (procedureId: string, f: RunFilters = {}) => {
    const q = new URLSearchParams();
    if (f.revision) q.set('revision', f.revision);
    if (f.state) q.set('state', f.state);
    if (f.assignee) q.set('assignee', f.assignee);
    if (f.issues) q.set('issues', '1');
    if (f.showInactive) q.set('show_inactive', '1');
    return api<RunSummary[]>(`/api/procedures/${seg(procedureId)}/runs?${q}`);
  },
  assigned: () => api<RunSummary[]>('/api/assigned'),
  orgUsers: (q = '') => api<OrgUser[]>(`/api/org-users?q=${seg(q)}`),
};

/** Every node in display order with its number (EDIT-04). */
export function flatNodes(content: RevisionContent): { number: string; node: NodeDef; parent: NodeDef | null }[] {
  const out: { number: string; node: NodeDef; parent: NodeDef | null }[] = [];
  content.steps.forEach((s, i) => {
    out.push({ number: `${i + 1}`, node: s, parent: null });
    s.children.forEach((c, j) => out.push({ number: `${i + 1}.${j + 1}`, node: c, parent: s }));
  });
  return out;
}
