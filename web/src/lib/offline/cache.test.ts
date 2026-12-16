import 'fake-indexeddb/auto';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import {
  cachedGet,
  clearCache,
  EVICT_AFTER_MS,
  evict,
  forgetPending,
  imagesIn,
  inWindow,
  MISS_RETRY_MS,
  OfflineError,
  passDue,
  QUICK_EVICT_AFTER_MS,
  REFRESH_EVERY_MS,
  readCached,
  saveCached,
  setKeep,
  warmImages,
  type LoadWindow,
} from './cache';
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

  it('off_02_photo_warmup_skips_history_and_revision_hashes', () => {
    const h = (c: string) => `sha256:${c.repeat(64)}`;
    const events = [{ seq: 1, prev_hash: h('0'), hash: h('1'), payload: { value: h('a') } }];
    const revision = { content_hash: h('2'), content: { nodes: [{ body: `see ![cell](${h('b')})`, images: [{ sha256: h('c') }] }] } };
    expect(imagesIn(events)).toEqual([h('a')]);
    expect(imagesIn(revision).sort()).toEqual([h('b'), h('c')]);
    expect(imagesIn({ hash: h('d'), locked_hash: h('e') })).toEqual([]);
  });

  it('off_02_background_refresh_only_while_on_screen', () => {
    const t0 = 1_000_000_000;
    expect(passDue(t0, 0, true)).toBe(true);
    expect(passDue(t0, 0, false)).toBe(false);
    expect(passDue(t0 + 60_000, t0, true)).toBe(false);
    expect(passDue(t0 + REFRESH_EVERY_MS, t0, true)).toBe(true);
    expect(passDue(t0 + 5 * REFRESH_EVERY_MS, t0, false)).toBe(false);
  });

  it('off_02_a_missing_photo_is_not_asked_for_again_for_a_day', async () => {
    const sha = `sha256:${'f'.repeat(64)}`;
    const ok = `sha256:${'e'.repeat(64)}`;
    const fetchMock = vi.fn((url: string) => Promise.resolve(new Response(null, { status: url.endsWith(sha) ? 404 : 200 })));
    vi.stubGlobal('fetch', fetchMock);
    try {
      const t0 = Date.now();
      await warmImages([sha, ok], t0);
      await warmImages([sha, ok], t0 + 10 * 60_000);
      expect(fetchMock.mock.calls.filter(([u]) => u.endsWith(sha))).toHaveLength(1);
      expect(fetchMock.mock.calls.filter(([u]) => u.endsWith(ok))).toHaveLength(2);
      await warmImages([sha], t0 + MISS_RETRY_MS + 1);
      expect(fetchMock.mock.calls.filter(([u]) => u.endsWith(sha))).toHaveLength(2);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  // NFR-06: a page opened before shows from its saved copy while the server answers.
  it('nfr_06_a_load_window_shows_the_saved_copy_and_says_when_the_server_differs', async () => {
    await saveCached('/api/procedures/p1', { v: 1 });
    await saveCached('/api/procedures/p2', { v: 2 });
    let answer!: (v: unknown) => void;
    const slow = () => new Promise<unknown>((r) => (answer = r));
    const w: LoadWindow = { mode: 'saved', since: Date.now(), stale: [] };
    let shown: unknown[] = [];
    await inWindow(w, async () => {
      shown = await Promise.all([cachedGet('/api/procedures/p1', slow), cachedGet('/api/procedures/p2', async () => ({ v: 2 }))]);
    });
    // Shown at once, before the server answered.
    expect(shown).toEqual([{ v: 1 }, { v: 2 }]);
    answer({ v: 9 });
    expect(await Promise.all(w.stale)).toEqual([true, false]);
    expect(await readCached('/api/procedures/p1')).toEqual({ v: 9 });
    // The second load takes the answers that came back, without asking again.
    const never = vi.fn(async () => ({ v: -1 }));
    let again: unknown;
    await inWindow({ mode: 'reuse', since: w.since, stale: [] }, async () => {
      again = await cachedGet('/api/procedures/p1', never);
    });
    expect(again).toEqual({ v: 9 });
    expect(never).not.toHaveBeenCalled();
    // Outside a window, network first as before.
    expect(await cachedGet('/api/procedures/p1', async () => ({ v: 10 }))).toEqual({ v: 10 });
  });

  it('nfr_06_nothing_saved_waits_for_the_server_and_losing_access_reloads', async () => {
    const w: LoadWindow = { mode: 'saved', since: Date.now(), stale: [] };
    let got: unknown;
    await inWindow(w, async () => {
      got = await cachedGet('/api/procedures/new', async () => ({ v: 1 }));
    });
    expect(got).toEqual({ v: 1 });
    expect(await Promise.all(w.stale)).toEqual([false]);
    await saveCached('/api/procedures/gone', { v: 1 });
    const w2: LoadWindow = { mode: 'saved', since: Date.now(), stale: [] };
    await inWindow(w2, () => cachedGet('/api/procedures/gone', () => Promise.reject(Object.assign(new Error('no'), { status: 403 }))));
    expect(await Promise.all(w2.stale)).toEqual([true]);
    expect(await readCached('/api/procedures/gone')).toBeUndefined();
  });

  it('nfr_06_overlapping_loads_each_close_their_own_window', async () => {
    await saveCached('/api/procedures/p1', { v: 1 });
    let endA!: () => void;
    const a = inWindow({ mode: 'saved', since: Date.now(), stale: [] }, () => new Promise<void>((r) => (endA = r)));
    const b = inWindow({ mode: 'saved', since: Date.now(), stale: [] }, async () => {});
    await b;
    endA();
    await a;
    // Both closed: reads are network first again.
    expect(await cachedGet('/api/procedures/p1', async () => ({ v: 2 }))).toEqual({ v: 2 });
  });

  it('nfr_06_the_same_read_at_once_is_one_request_but_never_across_a_write', async () => {
    const fetcher = vi.fn(async () => ({ v: 1 }));
    await Promise.all([cachedGet('/api/procedures/p1', fetcher), cachedGet('/api/procedures/p1', fetcher)]);
    expect(fetcher).toHaveBeenCalledTimes(1);
    const first = cachedGet('/api/procedures/p1', fetcher);
    forgetPending();
    await Promise.all([first, cachedGet('/api/procedures/p1', fetcher)]);
    expect(fetcher).toHaveBeenCalledTimes(3);
  });

  it('nfr_06_stk_15_inventory_is_saved_only_to_show_at_once', async () => {
    const path = '/api/workspaces/w1/inv/tree';
    expect(await cachedGet(path, async () => ({ v: 1 }), { quick: true })).toEqual({ v: 1 });
    // Never stands in offline.
    const offline = () => Promise.reject(new TypeError('Failed to fetch'));
    await expect(cachedGet(path, offline, { quick: true })).rejects.toBeInstanceOf(TypeError);
    // In a load window it shows, and offline the page loads again to say it can't.
    const w: LoadWindow = { mode: 'saved', since: Date.now(), stale: [] };
    let got: unknown;
    await inWindow(w, async () => {
      got = await cachedGet(path, offline, { quick: true });
    });
    expect(got).toEqual({ v: 1 });
    expect(await Promise.all(w.stale)).toEqual([true]);
    // A week unused and it's gone; offline copies (OFF-02b) keep their 30 days.
    vi.setSystemTime(Date.now() - QUICK_EVICT_AFTER_MS - DAY);
    await saveCached(path, { v: 1 }, { quick: true });
    await saveCached('/api/procedures/p1', { v: 1 });
    vi.useRealTimers();
    expect(await evict()).toBe(1);
    expect(await readCached(path)).toBeUndefined();
    expect(await readCached('/api/procedures/p1')).toBeDefined();
  });
});
