// OFF-02: everything opened or changed in the last 30 days is kept on the device and refreshed in
// the background while the app is on screen; "keep offline forever" items are never evicted (OFF-02a);
// the latest locked revision of every accessible procedure is always kept (OFF-02c).

import { openStore, getMeta, setMeta, type CachedResponse } from './db';

const DAY = 24 * 60 * 60 * 1000;
export const EVICT_AFTER_MS = 30 * DAY;
export const REFRESH_EVERY_MS = 10 * 60 * 1000;

/** Thrown when a request fails because the device is offline and nothing is cached. */
export class OfflineError extends Error {
  constructor(path: string) {
    super('You’re offline, and this isn’t saved on this device yet. Open it once while online, or use Keep offline in its menu.');
    this.name = `OfflineError(${path})`;
  }
}

export const isNetworkError = (e: unknown) => e instanceof TypeError || (e instanceof DOMException && e.name === 'AbortError');
const statusOf = (e: unknown) => (typeof e === 'object' && e !== null && 'status' in e ? (e as { status: number }).status : 0);

/** Which procedure/run a cached response belongs to (for keep-forever and purges). */
function owners(path: string, data: unknown): { procedureId?: string; runId?: string } {
  const d = data as Record<string, any> | null;
  let m = /^\/api\/procedures\/([^/?]+)/.exec(path);
  if (m) return { procedureId: m[1] };
  m = /^\/api\/revisions\/([^/?]+)/.exec(path);
  if (m) return { procedureId: d?.procedure_id };
  m = /^\/api\/runs\/([^/?]+)/.exec(path);
  if (m) return { runId: m[1], procedureId: d?.summary?.procedure_id ?? d?.run?.procedure_id };
  return {};
}

export async function readCached<T>(path: string): Promise<T | undefined> {
  return (await (await openStore()).get('responses', path))?.data as T | undefined;
}

/**
 * How a saved answer is used. `quick`: saved only so the page shows at once next time (inventory,
 * which is online-only, STK-15): never served offline, never refreshed in the background, and
 * dropped after a week unused.
 */
export interface SaveOpts {
  touch?: boolean;
  manifest?: boolean;
  quick?: boolean;
}

export const QUICK_EVICT_AFTER_MS = 7 * DAY;

export async function saveCached(path: string, data: unknown, opts: SaveOpts = {}) {
  const db = await openStore();
  const prev = await db.get('responses', path);
  const now = Date.now();
  const o = owners(path, data);
  const entry: CachedResponse & { manifest?: boolean } = {
    path,
    data,
    savedAt: now,
    usedAt: opts.touch === false ? (prev?.usedAt ?? 0) : now,
    procedureId: o.procedureId ?? prev?.procedureId,
    runId: o.runId ?? prev?.runId,
  };
  if (opts.quick) entry.quick = true;
  if (opts.manifest || (prev as { manifest?: boolean } | undefined)?.manifest) (entry as { manifest?: boolean }).manifest = true;
  await db.put('responses', entry);
}

/** SHR-08: drop everything cached for an item we no longer have access to. */
export async function purgeFor(path: string) {
  const db = await openStore();
  const entry = await db.get('responses', path);
  await db.delete('responses', path);
  if (entry?.procedureId) {
    for (const r of await db.getAllFromIndex('responses', 'procedureId', entry.procedureId)) await db.delete('responses', r.path);
  }
}

// ---- Reading through the cache ----------------------------------------------------------------

// Requests on their way, so two parts of the screen asking for the same thing share one. A write
// (forgetPending) cuts the sharing off, so nothing read after it can get an answer from before it.
const pending = new Map<string, Promise<unknown>>();

export function forgetPending() {
  pending.clear();
}

/** The network answer for `path`, saved for next time; shared with a request already on its way. */
function network<T>(path: string, fetcher: () => Promise<T>, opts: SaveOpts): Promise<T> {
  const mine = pending.get(path);
  if (mine) return mine as Promise<T>;
  // fetcher() runs before this request is listed, so a fetcher that itself reads through the
  // cache (the run page does) makes its own request rather than waiting on this one.
  const p = fetcher().then(
    async (data) => {
      await saveCached(path, data, opts).catch(() => {});
      if (pending.get(path) === p) pending.delete(path);
      return data;
    },
    async (e: unknown) => {
      if (pending.get(path) === p) pending.delete(path);
      const status = statusOf(e);
      // SHR-08: 403/404 means access is gone, so the saved copy goes too.
      if (status === 403 || status === 404) await purgeFor(path).catch(() => {});
      throw e;
    },
  );
  pending.set(path, p);
  return p;
}

/**
 * While a page first loads, its reads may show the saved copy at once (a window of mode `saved`):
 * the server's answer is still asked for, and `stale` collects whether it differed (or access went),
 * so the page can load again. That second load runs in a window of mode `reuse`, where reads take
 * the answers that came back since `since` instead of asking again.
 */
export interface LoadWindow {
  mode: 'saved' | 'reuse';
  since: number;
  stale: Promise<boolean>[];
}
// Windows open now, newest last: loads can overlap (a page's two loaders), and each closes its own.
const windows: LoadWindow[] = [];

/** Run `load` with `w` open; reads started while it runs (before it settles) use it. */
export async function inWindow(w: LoadWindow, load: () => unknown): Promise<void> {
  windows.push(w);
  try {
    await load();
  } catch {
    // the page shows its own errors
  } finally {
    windows.splice(windows.indexOf(w), 1);
  }
}

const SLOW_MS = 4_000;

/**
 * GET through the cache. Normally network first: on success the response is saved; on a network
 * failure the saved copy is returned, and on a slow network it's shown after a few seconds while
 * the answer still updates the cache. Inside a load window (above), the saved copy comes first.
 */
export function cachedGet<T>(path: string, fetcher: () => Promise<T>, opts: SaveOpts = {}): Promise<T> {
  const w = windows.at(-1);
  if (w?.mode === 'saved') {
    const net = network(path, fetcher, opts);
    net.catch(() => {}); // answered below, once the saved copy has been read
    const saved = readEntry(path);
    w.stale.push(
      saved.then(async (entry) => {
        if (!entry) return false;
        try {
          return JSON.stringify(await net) !== JSON.stringify(entry.data);
        } catch (e) {
          // Offline, a saved copy stands, except for what must be online (quick); signed out or
          // no access, the page loads again to say so.
          return isNetworkError(e) ? !!opts.quick : statusOf(e) !== 0;
        }
      }),
    );
    return saved.then((entry) => (entry ? (entry.data as T) : networkFirst(path, net, opts)));
  }
  if (w?.mode === 'reuse') {
    const mine = pending.get(path);
    if (mine) return mine as Promise<T>;
    return readEntry(path).then((entry) =>
      entry && entry.savedAt >= w.since ? (entry.data as T) : networkFirst(path, network(path, fetcher, opts), opts),
    );
  }
  return networkFirst(path, network(path, fetcher, opts), opts);
}

function readEntry(path: string): Promise<CachedResponse | undefined> {
  return openStore()
    .then((db) => db.get('responses', path))
    .catch(() => undefined);
}

async function networkFirst<T>(path: string, net: Promise<T>, opts: SaveOpts): Promise<T> {
  if (opts.quick) return net;
  try {
    net.catch(() => {}); // if the saved copy wins, a later failure is not an error
    // Slow network: show the saved copy after a few seconds; the answer still updates the cache.
    const slow = new Promise<T | undefined>((resolve) =>
      setTimeout(() => readCached<T>(path).then(resolve, () => resolve(undefined)), SLOW_MS),
    );
    const first = await Promise.race([net, slow]);
    return first !== undefined ? (first as T) : await net;
  } catch (e) {
    if (!isNetworkError(e)) throw e;
    const hit = await readCached<T>(path).catch(() => undefined);
    if (hit !== undefined) return hit;
    throw new OfflineError(path);
  }
}

// ---- Keep offline forever (OFF-02a) ---------------------------------------------------------

interface Keep {
  procedures: string[];
  runs: string[];
}

export async function keepSet(): Promise<Keep> {
  return (await getMeta<Keep>('keep')) ?? { procedures: [], runs: [] };
}

export async function setKeep(kind: 'procedures' | 'runs', id: string, on: boolean) {
  const k = await keepSet();
  const list = new Set(k[kind]);
  if (on) list.add(id);
  else list.delete(id);
  await setMeta('keep', { ...k, [kind]: [...list] });
}

// ---- Eviction (OFF-02b) ---------------------------------------------------------------------

/** Remove items untouched for 30 days unless kept forever, part of OFF-02c, or holding unsynced changes. */
export async function evict(now = Date.now()): Promise<number> {
  const db = await openStore();
  const keep = await keepSet();
  const all = await db.getAll('responses');
  // A run's detail and its event log go together: used when either was, kept when its procedure is.
  const runUsed = new Map<string, number>();
  const keptRuns = new Set([...keep.runs, ...(await db.getAll('outbox')).map((o) => o.runId)]);
  for (const r of all) {
    if (!r.runId) continue;
    runUsed.set(r.runId, Math.max(runUsed.get(r.runId) ?? 0, r.usedAt));
    if (r.procedureId && keep.procedures.includes(r.procedureId)) keptRuns.add(r.runId);
  }
  let removed = 0;
  for (const r of all) {
    const usedAt = r.runId ? (runUsed.get(r.runId) ?? r.usedAt) : r.usedAt;
    const kept =
      (r as { manifest?: boolean }).manifest || (r.procedureId && keep.procedures.includes(r.procedureId)) || (r.runId && keptRuns.has(r.runId));
    const old = r.quick ? now - usedAt > QUICK_EVICT_AFTER_MS : now - usedAt > EVICT_AFTER_MS && !kept && r.path.match(/^\/api\/(procedures|revisions|runs)\//);
    if (old) {
      await db.delete('responses', r.path);
      removed++;
    }
  }
  return removed;
}

/**
 * Sign-out: remove every offline copy (procedures, runs, parts) from this device, kept or not, so the
 * next person on a shared device doesn't see them. Changes waiting to sync stay; they're per user.
 */
export async function clearAllCopies(): Promise<void> {
  const db = await openStore();
  await db.clear('responses');
}

/** OFF-02d: clear everything that isn't kept forever or waiting to sync. */
export async function clearCache(): Promise<number> {
  return evict(Number.MAX_SAFE_INTEGER);
}

export async function cacheStats(): Promise<{ items: number; bytes: number | null; quota: number | null }> {
  const db = await openStore();
  const items = await db.count('responses');
  const est = navigator.storage?.estimate ? await navigator.storage.estimate().catch(() => null) : null;
  return { items, bytes: est?.usage ?? null, quota: est?.quota ?? null };
}

// ---- Background refresh and prefetch (OFF-02, OFF-02c) --------------------------------------

async function fetchJson(path: string): Promise<unknown> {
  const res = await fetch(path, { credentials: 'same-origin' });
  if (!res.ok) throw Object.assign(new Error(res.statusText), { status: res.status });
  return res.json();
}

async function refreshOne(path: string, opts: { manifest?: boolean } = {}) {
  try {
    const data = await fetchJson(path);
    await saveCached(path, data, { touch: false, manifest: opts.manifest });
    return data;
  } catch (e) {
    const status = statusOf(e);
    if (status === 403 || status === 404) await purgeFor(path);
    return undefined;
  }
}

// History entries and locked revisions carry sha256 hashes of their own; they aren't photos.
const HASH_KEYS = new Set(['hash', 'prev_hash', 'content_hash', 'locked_hash']);
const SHA = /sha256:[0-9a-f]{64}/g;

/** The photos referenced in recently used items: sha256 references anywhere but in a hash field. */
export function imagesIn(data: unknown): string[] {
  const found = new Set<string>();
  const walk = (v: unknown) => {
    if (typeof v === 'string') for (const m of v.match(SHA) ?? []) found.add(m);
    else if (Array.isArray(v)) v.forEach(walk);
    else if (v && typeof v === 'object') for (const [k, x] of Object.entries(v)) if (!HASH_KEYS.has(k)) walk(x);
  };
  walk(data);
  return [...found];
}

// A photo the server doesn't have for this user (404/403) isn't cached by the service worker, so
// without this it would be asked for again on every pass, from every open copy of the app.
const MISSES_KEY = 'imageMisses';
export const MISS_RETRY_MS = 24 * 60 * 60 * 1000;

/** Warm the image cache (served by the service worker); cached photos never reach the network. */
export async function warmImages(shas: string[], now = Date.now()) {
  const misses = Object.fromEntries(
    Object.entries((await getMeta<Record<string, number>>(MISSES_KEY)) ?? {}).filter(([, at]) => now - at < MISS_RETRY_MS),
  );
  for (const sha of shas.slice(0, 300)) {
    if (misses[sha]) continue;
    const res = await fetch(`/api/images/${sha}`, { credentials: 'same-origin' }).catch(() => null);
    if (res && (res.status === 403 || res.status === 404)) misses[sha] = now;
  }
  await setMeta(MISSES_KEY, misses);
}

let running = false;

/** One pass: manifest prefetch, refresh of recent and kept items, keep-forever runs, images. */
export async function syncCache() {
  if (running || !navigator.onLine) return;
  running = true;
  try {
    const db = await openStore();
    // OFF-02c: latest locked revision text of every accessible procedure (no images).
    const manifest = (await refreshOne('/api/offline/manifest')) as { procedure_id: string; revision_id: string | null }[] | undefined;
    for (const m of manifest ?? []) {
      if (!m.revision_id) continue;
      if (!(await db.get('responses', `/api/revisions/${m.revision_id}`))) await refreshOne(`/api/revisions/${m.revision_id}`, { manifest: true });
      if (!(await db.get('responses', `/api/procedures/${m.procedure_id}`))) await refreshOne(`/api/procedures/${m.procedure_id}`, { manifest: true });
    }
    // OFF-02: keep recently used items fresh.
    const keep = await keepSet();
    const now = Date.now();
    const recent = (await db.getAll('responses')).filter(
      (r) =>
        !r.quick &&
        now - r.savedAt > 60_000 &&
        (now - r.usedAt <= EVICT_AFTER_MS || (r.procedureId && keep.procedures.includes(r.procedureId)) || (r.runId && keep.runs.includes(r.runId))),
    );
    const shas: string[] = [];
    for (const r of recent) {
      const data = await refreshOne(r.path);
      if (data && now - r.usedAt <= EVICT_AFTER_MS) shas.push(...imagesIn(data));
    }
    // OFF-02a: a procedure kept forever keeps all its runs.
    for (const pid of keep.procedures) {
      const runs = (await refreshOne(`/api/procedures/${pid}/runs?show_inactive=1`)) as { id: string }[] | undefined;
      for (const r of runs ?? []) {
        await refreshOne(`/api/runs/${r.id}`);
        await refreshOne(`/api/runs/${r.id}/events`);
      }
      const proc = await refreshOne(`/api/procedures/${pid}`);
      for (const rev of ((proc as { revisions?: { id: string }[] } | undefined)?.revisions ?? [])) shas.push(...imagesIn(await refreshOne(`/api/revisions/${rev.id}`)));
    }
    await warmImages([...new Set(shas)]);
    await evict();
  } finally {
    running = false;
  }
}

let timer: ReturnType<typeof setInterval> | null = null;
let lastPass = 0;

/** A pass is due every 10 minutes, but only while the app is on screen: a tab left open in the
 * background, or a phone with the app put away, refreshes nothing until it's looked at again. */
export function passDue(now: number, last: number, visible: boolean): boolean {
  return visible && now - last >= REFRESH_EVERY_MS - 30_000;
}

export function startBackgroundCache() {
  if (timer) return;
  const visible = () => document.visibilityState === 'visible';
  const go = (force = false) => {
    if (force ? !visible() : !passDue(Date.now(), lastPass, visible())) return;
    lastPass = Date.now();
    syncCache().catch(() => {});
  };
  setTimeout(() => go(true), 5_000);
  timer = setInterval(() => go(), REFRESH_EVERY_MS);
  addEventListener('online', () => go(true));
  // Back on screen after the refresh fell due: catch up now rather than at the next tick.
  document.addEventListener('visibilitychange', () => go());
}

// ---- Recently used, for "Continue where you left off" (Home) and Settings --------------------

export interface RecentItems<R> {
  runs: R[];
  procedures: { id: string; title: string; usedAt: number; workspace_id: string | null }[];
}

/** Runs and procedures this device opened or changed, most recent first. */
export async function recentItems<R = unknown>(limit = 5): Promise<RecentItems<R>> {
  const db = await openStore();
  const all = (await db.getAll('responses')).filter((r) => r.usedAt > 0).sort((a, b) => b.usedAt - a.usedAt);
  const runs: R[] = [];
  const procedures: RecentItems<R>['procedures'] = [];
  for (const r of all) {
    if (/^\/api\/runs\/[^/]+$/.test(r.path)) {
      const summary = (r.data as { summary?: R } | null)?.summary;
      if (summary && runs.length < limit) runs.push(summary);
    } else if (/^\/api\/procedures\/[^/]+$/.test(r.path)) {
      const d = r.data as { id?: string; title?: string; workspace?: { id?: string } | null } | null;
      if (d?.id && d.title && procedures.length < limit) procedures.push({ id: d.id, title: d.title, usedAt: r.usedAt, workspace_id: d.workspace?.id ?? null });
    }
  }
  return { runs, procedures };
}

/** Names for ids kept offline, from the saved copies. */
export async function keptNames(): Promise<{ kind: 'procedures' | 'runs'; id: string; name: string }[]> {
  const keep = await keepSet();
  const out: { kind: 'procedures' | 'runs'; id: string; name: string }[] = [];
  for (const id of keep.procedures) {
    const d = await readCached<{ title?: string }>(`/api/procedures/${id}`).catch(() => undefined);
    out.push({ kind: 'procedures', id, name: d?.title ?? 'Procedure' });
  }
  for (const id of keep.runs) {
    const d = await readCached<{ summary?: { name: string; procedure_title: string; letter: string; number: number | null } }>(`/api/runs/${id}`).catch(
      () => undefined,
    );
    const s = d?.summary;
    out.push({ kind: 'runs', id, name: s ? `${s.procedure_title} Rev ${s.letter} Run ${s.number ?? '…'}${s.name ? ` — ${s.name}` : ''}` : 'Run' });
  }
  return out;
}
