// Runs API client (RUN-*, HIST-*).

import type { Size } from '../inventory/raw';
import { api, categoryParam, type CategoryQuery, type Role } from '../api';
import type { NodeDef, RevisionContent } from '../editor/content';
import type { Hlc } from '../ids';
import type { EventDraft, ImageAttachment, Label, MakeOutcome, PartPick, StoredEvent } from './events';
import type { MakeDerived, MakeInput, Tracking } from '../inventory/api';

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
  /** RUN-24: the category it's filed under (its procedure's when it started); `null`: not filed. */
  category_id: string | null;
  /** PROC-04: its procedure's number (`P00001`); the run is `P00001A RN3` (RUN-03b). */
  procedure_code?: string | null;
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
  /** MAKE-04: stock picked at a part check. */
  parts?: PartPick[];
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
  | { kind: 'discrepancy'; node_id: string }
  | { kind: 'scrapped'; part_id: string; name: string; qty: string; reason: string };

export type Remaining =
  | { kind: 'unresolved'; node_id: string }
  | { kind: 'missing_verification'; node_id: string; verification_id: string }
  | { kind: 'unresolved_substep'; node_id: string; substep_id: string };

export interface RunState {
  name: string;
  deadline: { utc_ms: number; tz: string } | null;
  assignees: string[];
  inactive: boolean;
  completion: { event_id: string; by: string; hlc: Hlc; make?: MakeOutcome | null } | null;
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

/** The serial numbers (or lot) a run was given when it started, for each thing it makes. */
export interface ReservedOutput {
  part_id: string;
  name: string;
  ipn: string;
  serials: string[];
  lot: string | null;
}

export interface RunDetail {
  run: RunPayload;
  role: Role;
  summary: RunSummary;
  /** Absent for a run started offline until it syncs, and for runs from before reservations. */
  reserved?: ReservedOutput[] | null;
}

export interface History {
  events: StoredEvent[];
  labels: Record<string, Label[]>;
  chain: { ok: true; head: string } | { ok: false; broken_at: number };
}

export interface EventResult {
  id: string;
  status: 'accepted' | 'rejected' | 'duplicate' | 'invalid';
  reason?: string;
}

export interface PickLine {
  index: number;
  source: 'check' | 'number' | 'plan';
  tracking: Tracking;
  picks: { item_id: string; qty: string }[];
  /** RAW-10: for a raw input, each piece's size and how many blanks it gives (`qty`, in blanks). */
  candidates: { item_id: string; label: string; name?: string | null; qty: string; expiry: string | null; location: string[] | null; size?: Size | null; per_piece?: number; pieces?: string; exact?: boolean; cuts?: number | null }[];
  kerf?: string;
}

/** MAKE-12: one thing taken for a run at the start (a blank is its own piece). */
export interface RunTaken {
  id: string;
  key: string;
  item_id: string;
  qty: string;
  location_id: string;
  label: string;
}

/** A run's input, with what's been taken for it already (MAKE-12). */
export type PlanInput = MakeInput & { taken: RunTaken[]; taken_qty: string; remaining: string; takeable: boolean };

export interface MakePlan extends Omit<MakeDerived, 'inputs'> {
  inputs: PlanInput[];
  picks: PickLine[];
  output_plan: { tracking: Tracking; next: string | null }[];
  mixes: { part_id: string; name: string | null; mixed: string; unit: string | null }[];
  locations: { id: string; path: string[] }[];
  install_targets: { item_id: string; label: string }[];
}

export interface MakeCompletion {
  inputs: { key: string; picks: { item_id: string; qty?: string; to_location_id?: string }[] }[];
  outputs: { index: number; good: string; scrapped?: string; reason?: string; location_id: string }[];
  install_into?: string;
  mixes?: { part_id: string; waste: string }[];
  /** MAKE-07: more was made (good + scrapped) than planned, and the person confirmed it. */
  over_plan?: boolean;
}

export interface RunFilters {
  revision?: string;
  state?: 'open' | 'completed' | '';
  assignee?: string;
  issues?: boolean;
  showInactive?: boolean;
  sort?: string;
}

/** UI-08: the run lists' orders. The first is the default (sent as no `sort`). */
export const RUN_SORTS = [
  { value: 'mine', label: 'Recently worked on by me' },
  { value: 'edited', label: 'Recently changed by anyone' },
  { value: 'deadline', label: 'Deadline soonest first' },
  { value: 'new', label: 'Newest first' },
  { value: 'old', label: 'Oldest first' },
  { value: 'serial', label: 'By procedure and run number' },
] as const;

const seg = encodeURIComponent;

/** A comment from an earlier run, shown under the same step in the editor. */
export interface PastComment {
  id: string;
  run_id: string;
  node_id: string;
  by: string;
  by_name: string | null;
  text: string;
  edited: boolean;
  images: ImageAttachment[];
  created_ms: number;
  run_name: string;
  run_number: number | null;
  letter: string;
  run_completed: boolean;
}

export const runsApi = {
  /** Every comment from this procedure's runs, newest first; `incomplete` while older runs are still being copied in. */
  pastComments: (procedureId: string) => api<{ comments: PastComment[]; incomplete: boolean }>(`/api/procedures/${seg(procedureId)}/run-comments`),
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
    if (f.sort) q.set('sort', f.sort);
    return api<RunSummary[]>(`/api/procedures/${seg(procedureId)}/runs?${q}`);
  },
  assigned: () => api<RunSummary[]>('/api/assigned'),
  /** The Runs view: every run in a workspace, filtered (check-on-the-teams-runs.md). */
  inWorkspace: (
    ws: string,
    f: { state?: string; assignee?: string; overdue?: boolean; issues?: boolean; procedure?: string; sort?: string; q?: string; category?: CategoryQuery } = {},
  ) => {
    const q = new URLSearchParams();
    if (f.q?.trim()) q.set('q', f.q.trim());
    if (categoryParam(f.category)) q.set('category', categoryParam(f.category));
    if (f.state) q.set('state', f.state);
    if (f.assignee) q.set('assignee', f.assignee);
    if (f.overdue) q.set('overdue', '1');
    if (f.issues) q.set('issues', '1');
    if (f.procedure) q.set('procedure', f.procedure);
    if (f.sort) q.set('sort', f.sort);
    const s = q.toString();
    return api<{ runs: RunSummary[]; assignees: { run_id: string; user_id: string; display_name: string }[] }>(`/api/workspaces/${seg(ws)}/runs${s ? `?${s}` : ''}`);
  },
  /** RUN-24: file it under a category of its workspace (`''`: take it out). */
  file: (id: string, category_id: string) => api<{ ok: true; category_id: string | null }>(`/api/runs/${seg(id)}`, { method: 'PATCH', body: JSON.stringify({ category_id }) }),
  /** UI-07: runs by serial ("Seal check Rev A Run 3") or name. */
  search: (q: string) => api<RunSummary[]>(`/api/runs/search?q=${encodeURIComponent(q)}`),
  /** MAKE-06/07: the build check and the pre-filled pick panel. */
  make: (id: string, made?: string[]) => api<MakePlan>(`/api/runs/${seg(id)}/make${made ? `?made=${made.map((m) => encodeURIComponent(m)).join(',')}` : ''}`),
  /** MAKE-12: take (pick, cut, use) a run's stock before it's done. Idempotent on `take_id`. */
  take: (id: string, take_id: string, inputs: MakeCompletion['inputs']) =>
    api<{ taken: RunTaken[]; offcuts: string[]; replayed: boolean }>(`/api/runs/${seg(id)}/take`, { method: 'POST', body: JSON.stringify({ take_id, inputs }) }),
  /** MAKE-13: cancel a run that uses stock: each line taken back to stock, or scrapped. */
  cancel: (id: string, event: EventDraft, lines: { id: string; as: 'good' | 'scrap' }[]) =>
    api<{ results: EventResult[] }>(`/api/runs/${seg(id)}/cancel`, { method: 'POST', body: JSON.stringify({ event, lines }) }),
  /** MAKE-07/08: online-only completion; stock posting and completion together or not at all. */
  complete: (id: string, event: EventDraft, completion: MakeCompletion | null) =>
    api<{ results: EventResult[]; outcome?: MakeOutcome }>(`/api/runs/${seg(id)}/complete`, { method: 'POST', body: JSON.stringify({ event, completion }) }),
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
