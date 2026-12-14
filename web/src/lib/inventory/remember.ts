// What this device remembers per workspace and per person, so repeat work is quick
// (docs/ui-flows/README.md, "remembered defaults"): the last locations stock went to, and the last
// reasons typed. Per person, so on a shared shop tablet nobody is offered someone else's reasons.
import { session } from '../session.svelte';

const key = (ws: string, what: string) => `procedures.${what}:${ws}:${session.me?.id ?? ''}`;

function read(ws: string, what: string): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(key(ws, what)) ?? '[]');
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
  } catch {
    return [];
  }
}

function push(ws: string, what: string, value: string, max: number) {
  const v = value.trim();
  if (!v) return;
  const list = [v, ...read(ws, what).filter((x) => x !== v)].slice(0, max);
  localStorage.setItem(key(ws, what), JSON.stringify(list));
}

/** Most recent first. The first is the default for the next Add stock. */
export const recentLocations = (ws: string) => read(ws, 'recentLocations');
export const useLocation = (ws: string, id: string) => push(ws, 'recentLocations', id, 5);

/** RAW-12: the category a material's pieces were last filed under, for its next Add stock. */
export const lastFiling = (ws: string, partId: string) => read(ws, `pieceFiling.${partId}`)[0] ?? '';
export const useFiling = (ws: string, partId: string, categoryId: string) => push(ws, `pieceFiling.${partId}`, categoryId, 1);

/** Reasons for corrections and use, most recent first. */
export const recentReasons = (ws: string) => read(ws, 'recentReasons');
export const useReason = (ws: string, reason: string) => push(ws, 'recentReasons', reason, 3);

/** Parts stock was last added to, for Add stock's "which part?" step. */
export interface RecentPart {
  id: string;
  name: string;
  ipn: string;
}
export function recentStockParts(ws: string): RecentPart[] {
  try {
    const v = JSON.parse(localStorage.getItem(key(ws, 'recentStockParts')) ?? '[]');
    return Array.isArray(v) ? v.filter((p) => p && typeof p.id === 'string' && typeof p.name === 'string') : [];
  } catch {
    return [];
  }
}
export function useStockPart(ws: string, p: RecentPart) {
  const list = [p, ...recentStockParts(ws).filter((r) => r.id !== p.id)].slice(0, 5);
  localStorage.setItem(key(ws, 'recentStockParts'), JSON.stringify(list));
}

/** Parts opened on this device, for the Parts tab's "Recently opened". */
export function recentOpenedParts(ws: string): RecentPart[] {
  try {
    const v = JSON.parse(localStorage.getItem(key(ws, 'recentOpenedParts')) ?? '[]');
    return Array.isArray(v) ? v.filter((p) => p && typeof p.id === 'string' && typeof p.name === 'string') : [];
  } catch {
    return [];
  }
}
export function openedPart(ws: string, p: RecentPart) {
  const list = [p, ...recentOpenedParts(ws).filter((r) => r.id !== p.id)].slice(0, 6);
  localStorage.setItem(key(ws, 'recentOpenedParts'), JSON.stringify(list));
}
