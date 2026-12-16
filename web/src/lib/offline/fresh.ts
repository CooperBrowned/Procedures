// NFR-06: a page opened before shows at once from what this device saved last time, then catches
// up: its reads still go to the server, and if any answer differs the page loads again (from those
// answers, without asking twice). The server is slow to answer the first request after a quiet
// spell, and this keeps that wait off the screen.

import { untrack } from 'svelte';
import { router } from '../router.svelte';
import { inWindow, type LoadWindow } from './cache';

/** Run a page's `load` with saved copies first; run it again if what the server says differs. */
export function savedFirst(load: () => unknown): Promise<void> {
  const path = untrack(() => router.path);
  const since = Date.now();
  const w: LoadWindow = { mode: 'saved', since, stale: [] };
  return inWindow(w, load).then(async () => {
    const changed = (await Promise.all(w.stale)).some(Boolean);
    // Gone to another page meanwhile: that page loads its own.
    if (changed && untrack(() => router.path) === path) await inWindow({ mode: 'reuse', since, stale: [] }, load);
  });
}
