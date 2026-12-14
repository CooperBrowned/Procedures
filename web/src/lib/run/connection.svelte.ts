// Live run (RUN-09, RT-04) that also works offline (OFF-03). Online, state is pushed by the run's
// Durable Object and changes go over the socket. Offline, or while changes are still waiting in the
// outbox, the screen shows the server's last events plus this device's pending ones, run through
// procedures-core in the browser (RT-01) — the same result the server will produce on sync.

import { localRunState } from '../core';
import { cachedGet, saveCached } from '../offline/cache';
import { outbox } from '../offline/outbox.svelte';
import { session } from '../session.svelte';
import { feedback } from '../ui/feedback.svelte';
import { runsApi, type EventResult, type History, type RunDetail, type RunPayload } from './api';
import { events as device } from './device';
import type { EventBody, EventDraft, StoredEvent } from './events';

export interface Lease {
  verification_id: string;
  user_id: string;
  name: string;
  key: string;
  expires_ms: number;
}

type Detail = RunDetail & { people?: Record<string, string> };

/** A draft shown as a run (see `RunConnection` with `preview`): nothing leaves this tab. */
export interface PreviewSetup {
  content: RunPayload['content'];
  procedureId: string;
  procedureTitle: string;
  letter: string;
}

export class RunConnection {
  detail = $state<Detail | null>(null);
  /** What the page shows: server state, plus this device's pending changes when there are any. */
  run = $state<RunPayload | null>(null);
  people = $state<Record<string, string>>({});
  status = $state<'connecting' | 'online' | 'offline'>('connecting');
  leases = $state<Lease[]>([]);
  typing = $state<Record<string, { text: string; name: string; at: number }>>({});
  myKey = $state<string | null>(null);
  /** Changes made here that haven't reached the server yet (OFF-05). */
  pending = $state(0);
  error = $state<string | null>(null);
  /**
   * Values typed but not yet sent (number and text fields commit on blur or after a pause).
   * Completing a step counts them, and sends them first (see `flushInputs`).
   */
  drafts = $state<Record<string, string>>({});

  private server: RunPayload | null = null;
  private events: StoredEvent[] = [];
  private ws: WebSocket | null = null;
  private closed = false;
  private retry = 0;
  private waiting = new Map<string, (r: EventResult) => void>();
  private eventsTimer: ReturnType<typeof setTimeout> | null = null;
  private unsubscribe: () => void;
  /** Sent over the socket, not acknowledged yet: shown at once, like the outbox. */
  private inflight: EventDraft[] = [];
  /** Counts rebuilds of what shows; see recompute. */
  private generation = 0;
  private flushers = new Set<() => Promise<void>>();
  /**
   * Preview mode: every change made so far, run through procedures-core in the browser exactly as
   * the server would, but never sent or stored. Null for a real run.
   */
  private previewEvents: EventDraft[] | null = null;

  constructor(
    readonly runId: string,
    preview?: PreviewSetup,
  ) {
    if (preview) {
      this.unsubscribe = () => {};
      this.startPreview(preview);
      return;
    }
    this.unsubscribe = outbox.onSynced((id) => {
      if (id === runId) this.load();
    });
    this.load();
    this.connect();
  }

  get role() {
    return this.detail?.role ?? 'viewer';
  }

  get isPreview() {
    return this.previewEvents !== null;
  }

  private async startPreview(p: PreviewSetup) {
    const me = session.me;
    const created = device.make(this.runId, {
      type: 'run.created',
      payload: { revision_id: 'preview', content_hash: 'preview', name: '', deadline: null, assignees: [] },
    });
    this.previewEvents = [created];
    try {
      const local = await localRunState(p.content, [], this.previewEvents, me?.id ?? '', 'editor');
      this.server = { run_id: this.runId, procedure_id: p.procedureId, revision_id: 'preview', content_hash: 'preview', content: p.content, ...local };
      this.run = this.server;
      this.people = me ? { [me.id]: me.display_name } : {};
      this.detail = {
        run: this.server,
        role: 'editor',
        people: this.people,
        summary: {
          id: this.runId,
          procedure_id: p.procedureId,
          revision_id: 'preview',
          letter: p.letter,
          procedure_title: p.procedureTitle,
          name: '',
          number: null,
          state: 'open',
          inactive: false,
          created_by: me?.id ?? '',
          creator_name: me?.display_name ?? '',
          created_ms: created.wall_ms,
          deadline_ms: null,
          deadline_tz: null,
          completed_ms: null,
          progress_total: local.progress.total,
          progress_completed: 0,
          progress_skipped: 0,
          issue_count: 0,
          updated_ms: created.wall_ms,
          category_id: null,
        },
      };
      this.status = 'online';
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /** Preview: apply changes locally with the same rules a real run uses. */
  private async submitPreview(bodies: EventBody[]): Promise<EventResult[]> {
    const drafts = bodies.map((b) => device.make(this.runId, b));
    const all = [...this.previewEvents!, ...drafts];
    const local = await localRunState(this.server!.content, [], all, session.me?.id ?? '', 'editor');
    const results = drafts.map((d) => (local.pending.find((r) => r.id === d.id) as EventResult | undefined) ?? { id: d.id, status: 'accepted' as const });
    // Keep only what was accepted, as the server's log would.
    const accepted = new Set(results.filter((r) => r.status === 'accepted').map((r) => r.id));
    this.previewEvents = [...this.previewEvents!, ...drafts.filter((d) => accepted.has(d.id))];
    this.run = { ...this.server!, ...local };
    for (const r of results) if (r.status === 'rejected' || r.status === 'invalid') feedback.toast(r.reason ?? 'That change was refused.', 'error');
    return results;
  }

  get canEdit() {
    return this.role === 'editor' || this.role === 'owner';
  }

  async load() {
    try {
      const [d, h] = await Promise.all([
        cachedGet<Detail>(`/api/runs/${this.runId}`, () => runsApi.get(this.runId) as Promise<Detail>),
        cachedGet<History>(`/api/runs/${this.runId}/events`, () => runsApi.history(this.runId)).catch(() => null),
      ]);
      // The live connection opens alongside this load and may already have delivered newer
      // state; the log only grows, so never step back to an older snapshot (otherwise the page
      // stays on it, e.g. a completed step shows "to do" again until the next change).
      const newer = !this.server || d.run.event_count >= this.server.event_count;
      this.detail = newer ? d : { ...d, run: this.server! };
      if (newer) this.server = d.run;
      if (h && h.events.length >= this.events.length) this.events = h.events;
      this.people = { ...(h as { people?: Record<string, string> } | null)?.people, ...d.people };
      this.error = null;
      await this.recompute();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  /**
   * Server state, or server events + pending drafts through the shared reducer. Rebuilds can
   * overlap (each awaits the reducer), so only the newest one may set what shows: an older one
   * finishing last would put back a view from before the latest acknowledgement, and nothing
   * would correct it until the next change.
   */
  private async recompute() {
    if (!this.server) return;
    const gen = ++this.generation;
    const pending = [...outbox.pendingFor(this.runId, session.me?.id), ...this.inflight];
    this.pending = pending.length;
    if (pending.length === 0) {
      this.run = this.server;
      return;
    }
    // The log is refetched a moment after each change, so it can trail the server's state. Built
    // on a short log, the view would drop changes the server already accepted; catch up first.
    if (this.events.length < this.server.event_count && navigator.onLine) {
      const h = await runsApi.history(this.runId).catch(() => null);
      if (h && h.events.length > this.events.length) this.events = h.events;
      if (gen !== this.generation) return;
    }
    const server = this.server;
    try {
      const local = await localRunState(server.content, this.events, pending, session.me?.id ?? '', this.role);
      if (gen === this.generation) this.run = { ...server, ...local };
    } catch (e) {
      console.error('local run state failed', e);
      if (gen === this.generation) this.run = this.server;
    }
  }

  /** When an event happened (wall clock of the device that made it), if it's in the log. */
  eventTime(eventId: string): number | null {
    return (
      this.events.find((e) => e.id === eventId)?.wall_ms ??
      this.inflight.find((e) => e.id === eventId)?.wall_ms ??
      this.previewEvents?.find((e) => e.id === eventId)?.wall_ms ??
      null
    );
  }

  /** Inputs register here so their unsent values go out before a step is completed. */
  registerFlush(fn: () => Promise<void>): () => void {
    this.flushers.add(fn);
    return () => this.flushers.delete(fn);
  }

  async flushInputs() {
    await Promise.all([...this.flushers].map((f) => f()));
  }

  name(userId: string | undefined | null): string {
    if (!userId) return 'Someone';
    if (userId === session.me?.id) return session.me.display_name;
    return this.people[userId] ?? 'Someone';
  }

  private connect() {
    if (this.closed) return;
    if (!navigator.onLine) {
      this.status = 'offline';
      addEventListener('online', () => this.connect(), { once: true });
      return;
    }
    this.status = 'connecting';
    const url = `${location.origin.replace(/^http/, 'ws')}/api/runs/${encodeURIComponent(this.runId)}/ws?wall_ms=${Date.now()}`;
    const ws = new WebSocket(url);
    this.ws = ws;
    ws.onopen = () => {
      this.status = 'online';
      this.retry = 0;
      if (outbox.pendingFor(this.runId, session.me?.id).length) outbox.flush();
    };
    ws.onmessage = (e) => this.onMessage(String(e.data));
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      if (this.closed) return;
      this.status = 'offline';
      setTimeout(() => this.connect(), Math.min(30_000, 500 * 2 ** this.retry++));
    };
  }

  private onMessage(text: string) {
    let msg: { type: string; [k: string]: unknown };
    try {
      msg = JSON.parse(text);
    } catch {
      return;
    }
    switch (msg.type) {
      case 'hello':
        this.myKey = msg.key as string;
        break;
      case 'state': {
        const run = msg.run as RunPayload;
        if (this.server && run.event_count < this.server.event_count) break;
        this.server = run;
        if (this.detail) {
          this.detail = { ...this.detail, run };
          saveCached(`/api/runs/${this.runId}`, this.detail, { touch: false }).catch(() => {});
        }
        // SYNC-05: keep this device's clock ahead of everything it has seen.
        for (const s of Object.values(run.state.nodes)) if (s.status !== 'unresolved') device.observe(s.hlc);
        this.refreshEventsSoon();
        this.recompute();
        break;
      }
      case 'ack':
        for (const r of msg.results as EventResult[]) {
          this.waiting.get(r.id)?.(r);
          this.waiting.delete(r.id);
        }
        break;
      case 'leases':
        this.leases = msg.leases as Lease[];
        break;
      case 'lease_denied':
        feedback.toast('Someone else is editing that field right now.', 'error');
        break;
      case 'typing':
        this.typing = { ...this.typing, [msg.verification_id as string]: { text: msg.text as string, name: msg.name as string, at: Date.now() } };
        break;
      case 'error':
        feedback.toast(String(msg.message), 'error');
        break;
    }
  }

  /** Keep the saved event log current so the run can continue offline at any moment. */
  private refreshEventsSoon() {
    if (this.eventsTimer) return;
    this.eventsTimer = setTimeout(async () => {
      this.eventsTimer = null;
      const h = await runsApi.history(this.runId).catch(() => null);
      if (!h || h.events.length < this.events.length) return;
      this.events = h.events;
      const people = (h as { people?: Record<string, string> }).people;
      if (people) this.people = { ...this.people, ...people };
      saveCached(`/api/runs/${this.runId}/events`, h, { touch: false }).catch(() => {});
    }, 1_500);
  }

  /** Submit changes. Online they're sent and acknowledged; otherwise they wait in the outbox. */
  async submit(...bodies: EventBody[]): Promise<EventResult[]> {
    if (this.previewEvents) return this.submitPreview(bodies);
    const drafts: EventDraft[] = bodies.map((b) => device.make(this.runId, b));
    saveCached(`/api/runs/${this.runId}`, this.detail, {}).catch(() => {}); // OFF-02: changed = recently used
    if (this.ws?.readyState === WebSocket.OPEN && navigator.onLine) {
      const acks = drafts.map((d) => new Promise<EventResult>((resolve) => this.waiting.set(d.id, resolve)));
      this.inflight.push(...drafts);
      this.ws.send(JSON.stringify({ type: 'submit', events: drafts }));
      this.recompute();
      const results = await Promise.race([Promise.all(acks), new Promise<null>((r) => setTimeout(() => r(null), 8_000))]);
      const ids = new Set(drafts.map((d) => d.id));
      this.inflight = this.inflight.filter((d) => !ids.has(d.id));
      if (results) {
        await this.recompute();
        for (const r of results) if (r.status === 'rejected' || r.status === 'invalid') feedback.toast(r.reason ?? 'That change was refused.', 'error');
        return results;
      }
      // No answer in time: keep them safe in the outbox (resending is deduplicated).
    }
    await outbox.add(this.runId, drafts);
    await this.recompute();
    const local = await localRunState(this.server!.content, this.events, outbox.pendingFor(this.runId, session.me?.id), session.me?.id ?? '', this.role).catch(
      () => null,
    );
    const results = drafts.map(
      (d) => (local?.pending.find((p) => p.id === d.id) as EventResult | undefined) ?? { id: d.id, status: 'accepted' as const },
    );
    for (const r of results) if (r.status === 'rejected' || r.status === 'invalid') feedback.toast(r.reason ?? 'That change would be refused.', 'error');
    return results;
  }

  private send(msg: object) {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify(msg));
  }

  /** RT-04: take or renew the exclusive edit lease on a text verification (online only, RT-06). */
  lease(verificationId: string) {
    this.send({ type: 'lease', verification_id: verificationId });
  }

  release(verificationId: string) {
    this.send({ type: 'release', verification_id: verificationId });
  }

  /** RT-04/05: live keystrokes go to others; they are not stored. */
  sendTyping(verificationId: string, text: string) {
    this.send({ type: 'typing', verification_id: verificationId, text });
  }

  heldByOther(verificationId: string): Lease | undefined {
    const now = Date.now();
    return this.leases.find((l) => l.verification_id === verificationId && l.key !== this.myKey && l.expires_ms > now);
  }

  destroy() {
    this.closed = true;
    this.ws?.close();
    this.unsubscribe();
    if (this.eventsTimer) clearTimeout(this.eventsTimer);
  }
}

/**
 * OFF-03: start a run with no connection. The run exists on this device at once (from the cached
 * locked revision) and is created on the server when the outbox syncs.
 */
export async function startRunOffline(created: EventDraft & { type: 'run.created' }, summary: Partial<RunDetail['summary']>, content: RunPayload['content']) {
  const me = session.me!;
  const local = await localRunState(content, [], [created], me.id, 'editor');
  const run: RunPayload = {
    run_id: created.run_id,
    procedure_id: summary.procedure_id!,
    revision_id: created.payload.revision_id,
    content_hash: created.payload.content_hash,
    content,
    ...local,
  };
  const detail: Detail = {
    run,
    role: 'editor',
    summary: {
      id: created.run_id,
      procedure_id: summary.procedure_id!,
      revision_id: created.payload.revision_id,
      letter: summary.letter ?? '',
      procedure_title: summary.procedure_title ?? '',
      name: created.payload.name,
      number: null,
      state: 'open',
      inactive: false,
      created_by: me.id,
      creator_name: me.display_name,
      created_ms: created.wall_ms,
      deadline_ms: created.payload.deadline?.utc_ms ?? null,
      deadline_tz: created.payload.deadline?.tz ?? null,
      completed_ms: null,
      progress_total: local.progress.total,
      progress_completed: 0,
      progress_skipped: 0,
      issue_count: 0,
      updated_ms: created.wall_ms,
      // RUN-24: the server files it where its procedure is when it syncs.
      category_id: null,
    },
    people: { [me.id]: me.display_name },
  };
  await saveCached(`/api/runs/${created.run_id}`, detail);
  await saveCached(`/api/runs/${created.run_id}/events`, { events: [], labels: {}, chain: { ok: true, head: '' }, people: {} });
  await outbox.add(created.run_id, [created]);
}
