import 'fake-indexeddb/auto';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { cachedGet, clearCache, EVICT_AFTER_MS, evict, OfflineError, readCached, saveCached, setKeep } from './cache';
import { openStore } from './db';

const DAY = 24 * 60 * 60 * 1000;

async function reset() {
  const db = await openStore();
  for (const s of ['responses', 'outbox', 'blobs', 'meta'] as const) await db.clear(s);
}

/** Save with a usedAt in the past, as if last opened `daysAgo` days ago. */
async function savedDaysAgo(path: string, data: unknown, daysAgo: number) {
  vi.setSystemTime(Date.now() - daysAgo * DAY);
  await saveCached(path, data);
  vi.useRealTimers();
}

const run = (id: string, procedureId: string) => ({ run: { procedure_id: procedureId }, summary: { procedure_id: procedureId, id } });

describe('offline cache', () => {
  beforeEach(async () => {
    vi.useRealTimers();
    await reset();
  });

  it('off_02b_untouched_items_are_evicted_after_30_days', async () => {
    await savedDaysAgo('/api/procedures/p-old', { id: 'p-old' }, 31);
    await savedDaysAgo('/api/procedures/p-new', { id: 'p-new' }, 29);
    expect(await evict()).toBe(1);
    expect(await readCached('/api/procedures/p-old')).toBeUndefined();
    expect(await readCached('/api/procedures/p-new')).toBeDefined();
  });

  it('off_02b_items_with_unsynced_changes_are_never_evicted', async () => {
    await savedDaysAgo('/api/runs/r1', run('r1', 'p1'), 40);
    const db = await openStore();
    await db.put('outbox', { id: 'e1', runId: 'r1', userId: 'u1', draft: {}, createdAt: 0, attempts: 0 });
    expect(await evict()).toBe(0);
    expect(await readCached('/api/runs/r1')).toBeDefined();
  });

  it('off_02a_keep_forever_survives_31_days_and_keeps_its_runs', async () => {
    await savedDaysAgo('/api/procedures/p1', { id: 'p1' }, 31);
    await savedDaysAgo('/api/revisions/v1', { procedure_id: 'p1' }, 31);
    await savedDaysAgo('/api/runs/r1', run('r1', 'p1'), 31);
    // The event log has no procedure id of its own; it goes with its run.
    await savedDaysAgo('/api/runs/r1/events', { events: [] }, 31);
    await savedDaysAgo('/api/runs/r2', run('r2', 'p2'), 31);
    await setKeep('procedures', 'p1', true);
    expect(await evict()).toBe(1);
    for (const p of ['/api/procedures/p1', '/api/revisions/v1', '/api/runs/r1', '/api/runs/r1/events']) expect(await readCached(p)).toBeDefined();
    expect(await readCached('/api/runs/r2')).toBeUndefined();
  });

  it('off_02a_a_kept_run_survives_alone', async () => {
    await savedDaysAgo('/api/runs/r1', run('r1', 'p1'), 31);
    await setKeep('runs', 'r1', true);
    expect(await evict()).toBe(0);
  });

  it('off_02b_run_events_are_used_when_their_run_is', async () => {
    await savedDaysAgo('/api/runs/r1/events', { events: [] }, 45);
    await saveCached('/api/runs/r1', run('r1', 'p1'));
    expect(await evict()).toBe(0);
  });

  it('off_02c_manifest_revisions_are_always_kept', async () => {
    vi.setSystemTime(Date.now() - 90 * DAY);
    await saveCached('/api/revisions/v9', { procedure_id: 'p9' }, { touch: false, manifest: true });
    vi.useRealTimers();
    expect(await evict(Date.now() + EVICT_AFTER_MS)).toBe(0);
  });

  it('off_02d_clear_keeps_kept_forever_items', async () => {
    await saveCached('/api/procedures/p1', { id: 'p1' });
    await saveCached('/api/procedures/p2', { id: 'p2' });
    await setKeep('procedures', 'p2', true);
    expect(await clearCache()).toBe(1);
    expect(await readCached('/api/procedures/p2')).toBeDefined();
  });

  it('off_02_network_first_falls_back_to_the_saved_copy', async () => {
    expect(await cachedGet('/api/procedures/p1', async () => ({ v: 1 }))).toEqual({ v: 1 });
    const offline = () => Promise.reject(new TypeError('Failed to fetch'));
    expect(await cachedGet('/api/procedures/p1', offline)).toEqual({ v: 1 });
    await expect(cachedGet('/api/procedures/missing', offline)).rejects.toBeInstanceOf(OfflineError);
  });

  it('shr_08_losing_access_purges_the_saved_copy', async () => {
    await saveCached('/api/procedures/p1', { id: 'p1' });
    await saveCached('/api/revisions/v1', { procedure_id: 'p1' });
    const forbidden = () => Promise.reject(Object.assign(new Error('forbidden'), { status: 403 }));
    await expect(cachedGet('/api/procedures/p1', forbidden)).rejects.toThrow();
    expect(await readCached('/api/procedures/p1')).toBeUndefined();
    expect(await readCached('/api/revisions/v1')).toBeUndefined();
  });
});
