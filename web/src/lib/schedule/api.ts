import { api } from '../api';

// v0.3 SCHED-01..10: goals ("2 × S00012B by 1 March") and their tasks. A goal is `G00001`; its
// tasks are numbered in it, `G00001 TK2`, as runs are in their procedure (`P00001A RN3`).

export type RowKind = 'make' | 'buy' | 'stock';
export type Choice = 'make' | 'buy' | 'no_stock';
export type Flag = 'no_procedure' | 'no_time' | 'no_lead_time' | 'truncated';

export interface Maker {
  procedure_id: string;
  revision_id: string;
  letter: string;
  title: string;
  code: string | null;
  per_run: string;
  build_hours: string | null;
}

/** One row of a plan (SCHED-02): a task, or a line stock covers. Dates are YYYY-MM-DD. */
export interface PlanRow {
  key: string;
  parent: string | null;
  depth: number;
  kind: RowKind;
  part_id: string;
  revision_id: string | null;
  name: string;
  ipn: string;
  need: string;
  in_stock: string;
  qty: string;
  runs: number;
  maker: Maker | null;
  hours: string | null;
  days: number;
  start: string | number;
  end: string | number;
  flags: Flag[];
}

export interface StockWarning {
  part_id: string;
  goals: { id: string; code: string; title: string }[];
}

export interface GoalAsk {
  part_id: string;
  revision_id?: string | null;
  qty: string;
  due: string;
  title?: string;
  owner_id?: string;
  use_stock?: boolean;
  choices?: Record<string, Choice>;
}

export interface PlanPreview {
  revision_id: string | null;
  title: string;
  rows: (PlanRow & { start: string; end: string })[];
  warnings: StockWarning[];
}

export type GoalState = 'active' | 'done' | 'cancelled';

export interface GoalSummary {
  id: string;
  code: string;
  number: number;
  title: string;
  part_id: string;
  revision_id: string | null;
  part_ipn: string;
  part_name: string;
  qty: string;
  due: string;
  owner_id: string | null;
  owner_name: string | null;
  state: GoalState;
  /** Make and buy tasks; how many are done; how many should have started and haven't. */
  tasks: number;
  done: number;
  late: number;
  created_ms: number;
  updated_ms: number;
}

export interface Goal extends Omit<GoalSummary, 'tasks' | 'done' | 'late'> {
  workspace_id: string;
  use_stock: number;
  choices: string;
  planned_ms: number;
  created_by: string;
}

export interface GoalTask {
  id: string;
  key: string;
  number: number | null;
  kind: RowKind;
  part_id: string;
  procedure_id: string | null;
  runs_needed: number;
  start: string;
  end: string;
  pinned_end: string | null;
  owner_id: string | null;
  owner_name: string | null;
  ordered_on: string | null;
  /** False for a task a re-plan dropped that still has runs. */
  live: boolean;
  row: PlanRow;
}

export interface GoalRun {
  id: string;
  goal_task_id: string;
  number: number | null;
  name: string;
  state: 'open' | 'completed';
  deadline_ms: number | null;
  progress_total: number;
  progress_completed: number;
  progress_skipped: number;
  letter: string;
  procedure_code: string | null;
  procedure_title: string;
}

export interface GoalDetail {
  goal: Goal;
  tasks: GoalTask[];
  runs: GoalRun[];
  warnings: StockWarning[];
  today: string;
}

const json = (method: string, body: unknown): RequestInit => ({ method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) });
const ws = (id: string) => `/api/workspaces/${encodeURIComponent(id)}`;
const goal = (id: string) => `/api/goals/${encodeURIComponent(id)}`;

/** Today on this device, YYYY-MM-DD: lateness is judged by the viewer's calendar. */
export function today(d = new Date()): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

export const goalsApi = {
  list: (wsId: string) => api<GoalSummary[]>(`${ws(wsId)}/goals?today=${today()}`),
  preview: (wsId: string, ask: GoalAsk) => api<PlanPreview>(`${ws(wsId)}/goals/plan`, json('POST', ask)),
  create: (wsId: string, ask: GoalAsk) => api<{ id: string; code: string }>(`${ws(wsId)}/goals`, json('POST', ask)),
  get: (id: string) => api<GoalDetail>(`${goal(id)}?today=${today()}`),
  update: (id: string, changes: { title?: string; due?: string; owner_id?: string; state?: GoalState }) => api<{ ok: true }>(goal(id), json('PATCH', changes)),
  replan: (id: string, use_stock?: boolean) => api<{ ok: true }>(`${goal(id)}/replan`, json('POST', use_stock === undefined ? {} : { use_stock })),
  updateTask: (id: string, taskId: string, changes: { owner_id?: string; pinned_end?: string | null; ordered_on?: string | null; choice?: Choice | null }) =>
    api<{ ok: true }>(`${goal(id)}/tasks/${encodeURIComponent(taskId)}`, json('PATCH', changes)),
};

/** `G00001 TK2`. */
export function taskNumber(goalCode: string, t: { number: number | null }): string | null {
  return t.number == null ? null : `${goalCode} TK${t.number}`;
}

/** Days from one date to another (YYYY-MM-DD), in whole days. */
export function daysBetween(a: string, b: string): number {
  return Math.round((Date.UTC(+b.slice(0, 4), +b.slice(5, 7) - 1, +b.slice(8, 10)) - Date.UTC(+a.slice(0, 4), +a.slice(5, 7) - 1, +a.slice(8, 10))) / 86_400_000);
}

export function addDays(d: string, n: number): string {
  const t = new Date(Date.UTC(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10) + n));
  return t.toISOString().slice(0, 10);
}

/** `Mar 1`, or `Mar 1, 2028` outside this year. */
export function shortDate(d: string, now = new Date()): string {
  const t = new Date(Date.UTC(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10)));
  const opts: Intl.DateTimeFormatOptions = { month: 'short', day: 'numeric', timeZone: 'UTC' };
  if (t.getUTCFullYear() !== now.getFullYear()) opts.year = 'numeric';
  return t.toLocaleDateString(undefined, opts);
}

export type TaskState = 'planned' | 'ordered' | 'running' | 'done' | 'late' | 'stock';

/**
 * SCHED-08/09: where a task stands. A make task is running once it has runs and done when they've
 * all completed; a buy task is done once ordered. Late: it should have started and hasn't.
 */
export function taskState(t: GoalTask, runs: GoalRun[], now: string): TaskState {
  if (t.kind === 'stock') return 'stock';
  if (t.kind === 'buy') return t.ordered_on ? 'ordered' : t.start < now ? 'late' : 'planned';
  const mine = runs.filter((r) => r.goal_task_id === t.id);
  if (t.runs_needed > 0 && mine.filter((r) => r.state === 'completed').length >= t.runs_needed) return 'done';
  if (mine.length) return t.end < now ? 'late' : 'running';
  return t.start < now ? 'late' : 'planned';
}

export const STATE_LABEL: Record<TaskState, string> = {
  planned: 'Planned',
  ordered: 'Ordered',
  running: 'Runs open',
  done: 'Done',
  late: 'Late',
  stock: 'In stock',
};

/** Hands-on hours per owner, for the goal's open make tasks (SCHED-04, Q4). */
export function hoursByOwner(tasks: GoalTask[]): { owner: string; hours: number }[] {
  const by = new Map<string, number>();
  for (const t of tasks) {
    if (!t.live || t.kind !== 'make' || !t.row.hours) continue;
    const who = t.owner_name ?? 'Nobody';
    by.set(who, (by.get(who) ?? 0) + Number(t.row.hours));
  }
  return [...by].map(([owner, hours]) => ({ owner, hours })).sort((a, b) => b.hours - a.hours);
}
