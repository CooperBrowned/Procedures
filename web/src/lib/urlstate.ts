// Small view options (filters, "Show inactive") live in the query string, so Back, reload and
// shared links keep them.

import { router } from './router.svelte';

export function setParam(name: string, value: string | null) {
  const params = new URLSearchParams(location.search);
  if (value === null || value === '') params.delete(name);
  else params.set(name, value);
  const q = params.toString();
  router.go(`${location.pathname}${q ? `?${q}` : ''}`, { replace: true });
}

export const flag = (name: string) => router.param(name) === '1';
export const setFlag = (name: string, on: boolean) => setParam(name, on ? '1' : null);
