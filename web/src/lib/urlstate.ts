// Small view options (filters, "Show inactive") live in the query string, so Back, reload and
// shared links keep them.

import { router } from './router.svelte';

// `push`: a step the user expects Back to undo (opening a category), not a view option.
export function setParam(name: string, value: string | null, { push = false } = {}) {
  const params = new URLSearchParams(location.search);
  if (value === null || value === '') params.delete(name);
  else params.set(name, value);
  const q = params.toString();
  router.go(`${location.pathname}${q ? `?${q}` : ''}`, { replace: !push });
}

export const flag = (name: string) => router.param(name) === '1';
export const setFlag = (name: string, on: boolean) => setParam(name, on ? '1' : null);
