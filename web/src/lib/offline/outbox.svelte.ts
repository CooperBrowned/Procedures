// SYNC-01..03, OFF-05, OFF-07: changes made on this device wait here until they reach the server.
// Photos go first, then each run's events in the order they were made. Sending again is safe:
// the server deduplicates by event id (SYNC-02). Nothing is dropped; refusals stay visible.

import { connection } from '../connection.svelte';
import type { EventDraft } from '../run/events';
import { session } from '../session.svelte';
import { feedback } from '../ui/feedback.svelte';
import { isNetworkError, saveCached } from './cache';
import { openStore, type OutboxItem, type PendingBlob } from './db';

// PLAT-03: small batches keep each sync request well inside the free plan's CPU limit.
const MAX_BATCH = 50;
const MAX_BACKOFF_MS = 5 * 60 * 1000;

class Outbox {
  items = $state<OutboxItem[]>([]);
  blobs = $state<Omit<PendingBlob, 'blob'>[]>([]);
  syncing = $state(false);
  /** Why the last attempt stopped (offline, signed out…), shown in the pending list. */
  status = $state<string | null>(null);
  /** Stuck until the user signs in again: worth a banner, not just a line in a dialog. */
  needsSignIn = $state(false);

  private retryMs = 2_000;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private listeners = new Set<(runId: string) => void>();

  get count() {
    return this.items.length + this.blobs.length;
  }

  async refresh() {
    const db = await openStore();
    this.items = (await db.getAllFromIndex('outbox', 'createdAt')) as OutboxItem[];
    this.blobs = (await db.getAll('blobs')).map(({ blob: _b, ...rest }) => rest);
    connection.unsynced = this.count;
  }

  /** Drafts for one run that haven't reached the server yet (for local state). */
  pendingFor(runId: string, userId: string | undefined): EventDraft[] {
    return this.items.filter((i) => i.runId === runId && i.userId === userId && !i.rejected).map((i) => i.draft as EventDraft);
  }

  async add(runId: string, drafts: EventDraft[]) {
    const userId = session.me?.id;
    if (!userId) throw new Error('Sign in to make changes.');
    const db = await openStore();
    const tx = db.transaction('outbox', 'readwrite');
    const now = Date.now();
    drafts.forEach((d, i) => tx.store.put({ id: d.id, runId, userId, draft: d, createdAt: now + i / 1000, attempts: 0 }));
    await tx.done;
    await this.refresh();
    this.schedule(0);
  }

  async addBlob(b: Omit<PendingBlob, 'userId' | 'createdAt' | 'attempts'>) {
    const userId = session.me?.id;
    if (!userId) throw new Error('Sign in to add photos.');
    const db = await openStore();
    if (!(await db.get('blobs', b.sha))) await db.put('blobs', { ...b, userId, createdAt: Date.now(), attempts: 0 });
    await this.refresh();
    this.schedule(0);
  }

  /** Called with a run id whenever that run's changes reached the server. */
  onSynced(fn: (runId: string) => void): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  schedule(ms = this.retryMs) {
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => this.flush().catch(() => {}), ms);
  }

  async flush() {
    if (this.syncing) return;
    await this.refresh();
    if (this.count === 0) {
      this.status = null;
      return;
    }
    if (!navigator.onLine) {
      this.status = 'Offline. Changes will sync when you reconnect.';
      return;
    }
    const me = session.me?.id;
    if (!me) {
      this.status = 'Sign in again to sync your changes.';
      this.needsSignIn = true;
      return;
    }
    this.needsSignIn = false;
    this.syncing = true;
    try {
      await this.uploadBlobs(me);
      await this.sendEvents(me);
      this.retryMs = 2_000;
      this.status = null;
    } catch (e) {
      if (isNetworkError(e)) {
        this.status = 'Connection lost. Retrying…';
        this.retryMs = Math.min(MAX_BACKOFF_MS, this.retryMs * 2);
        this.schedule();
      } else if ((e as { status?: number }).status === 401) {
        this.status = 'Your session expired. Sign in again to sync your changes.';
        this.needsSignIn = true;
      } else {
        this.status = e instanceof Error ? e.message : String(e);
        this.retryMs = Math.min(MAX_BACKOFF_MS, this.retryMs * 2);
        this.schedule();
      }
    } finally {
      this.syncing = false;
      await this.refresh();
    }
  }

  private async uploadBlobs(me: string) {
    const db = await openStore();
    for (const b of await db.getAll('blobs')) {
      if (b.userId !== me) continue;
      const q = new URLSearchParams({ procedure_id: b.procedureId, variant: b.variant, sha256: b.sha, width: String(b.width), height: String(b.height) });
      const headers: Record<string, string> = { 'Content-Type': b.blob.type || 'image/jpeg' };
      if (b.metadata && b.variant === 'compressed') {
        const bytes = new TextEncoder().encode(JSON.stringify(b.metadata));
        headers['X-Image-Metadata'] = btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
      }
      const res = await fetch(`/api/images?${q}`, { method: 'POST', body: b.blob, headers, credentials: 'same-origin' });
      if (res.ok) {
        // Keep it viewable offline from the image cache, then drop the pending copy.
        const cache = await caches.open('images').catch(() => null);
        await cache?.put(`/api/images/${b.sha}`, new Response(b.blob, { headers: { 'Content-Type': b.blob.type } })).catch(() => {});
        await db.delete('blobs', b.sha);
      } else if (res.status === 401) {
        throw Object.assign(new Error('signed out'), { status: 401 });
      } else {
        // IMG-08: storage full keeps photos on the device until there's room.
        const body = await res.json().catch(() => null);
        await db.put('blobs', { ...b, attempts: b.attempts + 1, error: body?.error === 'storage_full' ? 'Storage is full' : (body?.error ?? res.statusText) });
      }
    }
  }

  private async sendEvents(me: string) {
    const db = await openStore();
    const all = ((await db.getAllFromIndex('outbox', 'createdAt')) as OutboxItem[]).filter((i) => i.userId === me && !i.rejected);
    const byRun = new Map<string, OutboxItem[]>();
    for (const i of all) byRun.set(i.runId, [...(byRun.get(i.runId) ?? []), i]);
    let refused = 0;

    for (const [runId, items] of byRun) {
      let queue = items;
      // A run started offline is created first (OFF-03).
      const first = queue[0]!.draft as EventDraft;
      if (first.type === 'run.created') {
        const res = await fetch('/api/runs', { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ event: first }) });
        if (res.status === 401) throw Object.assign(new Error('signed out'), { status: 401 });
        if (res.ok) await db.delete('outbox', first.id);
        else {
          const body = await res.json().catch(() => null);
          await db.put('outbox', { ...queue[0]!, attempts: queue[0]!.attempts + 1, rejected: true, error: body?.error ?? res.statusText });
          refused++;
          continue;
        }
        queue = queue.slice(1);
      }
      for (let i = 0; i < queue.length; i += MAX_BATCH) {
        const batch = queue.slice(i, i + MAX_BATCH);
        const res = await fetch(`/api/runs/${encodeURIComponent(runId)}/events`, {
          method: 'POST',
          credentials: 'same-origin',
          headers: { 'Content-Type': 'application/json' },
          // SYNC-06: the server compares this with its own clock to flag skewed devices.
          body: JSON.stringify({ events: batch.map((b) => b.draft), connect_wall_ms: Date.now() }),
        });
        if (res.status === 401) throw Object.assign(new Error('signed out'), { status: 401 });
        if (!res.ok) {
          const body = await res.json().catch(() => null);
          for (const b of batch) await db.put('outbox', { ...b, attempts: b.attempts + 1, rejected: res.status === 403, error: body?.error ?? res.statusText });
          if (res.status !== 403) throw Object.assign(new Error(body?.error ?? res.statusText), { status: res.status });
          refused += batch.length;
          continue;
        }
        const { results } = (await res.json()) as { results: { id: string; status: string; reason?: string }[] };
        for (const r of results) {
          // Accepted, duplicate and server-stored rejections are all on the server now (SYNC-03).
          if (r.status === 'invalid') {
            const item = batch.find((b) => b.id === r.id);
            if (item) await db.put('outbox', { ...item, rejected: true, error: r.reason });
          } else await db.delete('outbox', r.id);
          if (r.status === 'rejected' || r.status === 'invalid') refused++;
        }
      }
      // Fresh copies for offline use, then let open views know.
      for (const path of [`/api/runs/${runId}`, `/api/runs/${runId}/events`]) {
        const res = await fetch(path, { credentials: 'same-origin' }).catch(() => null);
        if (res?.ok) await saveCached(path, await res.json(), { touch: false });
      }
      for (const fn of this.listeners) fn(runId);
    }
    if (refused) feedback.toast(`${refused} change${refused === 1 ? ' was' : 's were'} refused by the server. They're kept in the run history.`, 'error');
  }
}

export const outbox = new Outbox();

export function startOutbox() {
  outbox.refresh().then(() => outbox.flush());
  addEventListener('online', () => outbox.schedule(500));
  setInterval(() => outbox.count && outbox.flush(), 30_000);
}
