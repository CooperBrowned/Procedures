// Live run (RUN-09, RT-04): state pushed by the run's Durable Object, events submitted over the
// socket (or HTTP when it's down), text leases and live typing from others.

import { connection } from '../connection.svelte';
import { feedback } from '../ui/feedback.svelte';
import { runsApi, type EventResult, type RunDetail, type RunPayload } from './api';
import { events as device } from './device';
import type { EventBody, EventDraft } from './events';

export interface Lease {
  verification_id: string;
  user_id: string;
  name: string;
  key: string;
  expires_ms: number;
}

export class RunConnection {
  detail = $state<RunDetail | null>(null);
  run = $state<RunPayload | null>(null);
  people = $state<Record<string, string>>({});
  status = $state<'connecting' | 'online' | 'offline'>('connecting');
  leases = $state<Lease[]>([]);
  typing = $state<Record<string, { text: string; name: string; at: number }>>({});
  myKey = $state<string | null>(null);
  pending = $state(0);
  error = $state<string | null>(null);

  private ws: WebSocket | null = null;
  private closed = false;
  private retry = 0;
  private waiting = new Map<string, (r: EventResult) => void>();
  private refreshTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(readonly runId: string) {
    this.load();
    this.connect();
  }

  get role() {
    return this.detail?.role ?? 'viewer';
  }

  get canEdit() {
    return this.role === 'editor' || this.role === 'owner';
  }

  async load() {
    try {
      const d = await runsApi.get(this.runId);
      this.detail = d;
      this.run = d.run;
      this.people = (d as RunDetail & { people?: Record<string, string> }).people ?? {};
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  name(userId: string | undefined | null): string {
    if (!userId) return 'Someone';
    return this.people[userId] ?? 'Someone';
  }

  private connect() {
    if (this.closed) return;
    this.status = 'connecting';
    const url = `${location.origin.replace(/^http/, 'ws')}/api/runs/${encodeURIComponent(this.runId)}/ws?wall_ms=${Date.now()}`;
    const ws = new WebSocket(url);
    this.ws = ws;
    ws.onopen = () => {
      this.status = 'online';
      this.retry = 0;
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
        this.run = run;
        // SYNC-05: keep this device's clock ahead of everything it has seen.
        for (const s of Object.values(run.state.nodes)) if (s.status !== 'unresolved') device.observe(s.hlc);
        if (this.hasUnknownPeople(run)) this.refreshPeopleSoon();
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

  private hasUnknownPeople(run: RunPayload): boolean {
    const ids = [
      ...Object.values(run.state.nodes).flatMap((s) => (s.status === 'unresolved' ? [] : [s.by])),
      ...Object.values(run.state.comments).map((c) => c.by),
      ...run.state.assignees,
    ];
    return ids.some((id) => !(id in this.people));
  }

  private refreshPeopleSoon() {
    if (this.refreshTimer) return;
    this.refreshTimer = setTimeout(async () => {
      this.refreshTimer = null;
      const d = await runsApi.get(this.runId).catch(() => null);
      if (d) this.people = (d as RunDetail & { people?: Record<string, string> }).people ?? this.people;
    }, 300);
  }

  /** Submit events; resolves with each result. Rejections are shown to the user. */
  async submit(...bodies: EventBody[]): Promise<EventResult[]> {
    const drafts: EventDraft[] = bodies.map((b) => device.make(this.runId, b));
    this.pending += drafts.length;
    connection.unsynced += drafts.length;
    try {
      let results: EventResult[];
      if (this.ws?.readyState === WebSocket.OPEN) {
        const acks = drafts.map((d) => new Promise<EventResult>((resolve) => this.waiting.set(d.id, resolve)));
        this.ws.send(JSON.stringify({ type: 'submit', events: drafts }));
        results = await Promise.race([
          Promise.all(acks),
          new Promise<EventResult[]>((_, reject) => setTimeout(() => reject(new Error('timeout')), 10_000)),
        ]).catch(async () => (await runsApi.submit(this.runId, drafts)).results);
      } else {
        results = (await runsApi.submit(this.runId, drafts)).results;
        await this.load();
      }
      for (const r of results) if (r.status === 'rejected' || r.status === 'invalid') feedback.toast(r.reason ?? 'That change was refused.', 'error');
      return results;
    } catch (e) {
      feedback.toast(`Couldn't save: ${e instanceof Error ? e.message : String(e)}`, 'error');
      return [];
    } finally {
      this.pending -= drafts.length;
      connection.unsynced = Math.max(0, connection.unsynced - drafts.length);
    }
  }

  private send(msg: object) {
    if (this.ws?.readyState === WebSocket.OPEN) this.ws.send(JSON.stringify(msg));
  }

  /** RT-04: take or renew the exclusive edit lease on a text verification. */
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

  /** The lease on a field held by someone else, if any. */
  heldByOther(verificationId: string): Lease | undefined {
    const now = Date.now();
    return this.leases.find((l) => l.verification_id === verificationId && l.key !== this.myKey && l.expires_ms > now);
  }

  destroy() {
    this.closed = true;
    this.ws?.close();
    if (this.refreshTimer) clearTimeout(this.refreshTimer);
  }
}
