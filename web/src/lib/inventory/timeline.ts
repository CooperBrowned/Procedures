// BOM-09: date helpers for the build timeline. Dates are YYYY-MM-DD calendar days; "today" is
// the device's, so "if started today" matches the viewer's calendar.

/** Today on this device, YYYY-MM-DD. */
export function localToday(d = new Date()): string {
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

const utc = (d: string) => Date.UTC(+d.slice(0, 4), +d.slice(5, 7) - 1, +d.slice(8, 10));

/** Whole days from `a` to `b`. */
export function daysBetween(a: string, b: string): number {
  return Math.round((utc(b) - utc(a)) / 86_400_000);
}

export function addDays(d: string, n: number): string {
  return new Date(utc(d) + n * 86_400_000).toISOString().slice(0, 10);
}

/** `Jan 23`, with the year when it isn't `thisYear`. */
export function shortDate(d: string, thisYear = new Date().getFullYear()): string {
  const t = new Date(utc(d));
  return t.toLocaleDateString(undefined, { month: 'short', day: 'numeric', timeZone: 'UTC', ...(t.getUTCFullYear() !== thisYear ? { year: 'numeric' } : {}) });
}

/**
 * Where to put date marks along a span of `days` days from `start`: about six, on whole weeks once
 * the span is long enough. Returns offsets in days (0 and the end are always included).
 */
export function ticks(days: number): number[] {
  if (days <= 0) return [0];
  const step = days <= 7 ? 1 : days <= 14 ? 2 : days <= 49 ? 7 : days <= 120 ? 14 : Math.ceil(days / 6 / 7) * 7;
  const out: number[] = [];
  for (let i = 0; i < days; i += step) out.push(i);
  // The end, with its label (often with a year) clear of the last mark's, on a phone too.
  if (out.length > 1 && days - out.at(-1)! < step * 0.75) out.pop();
  out.push(days);
  return out;
}

/** `3 d`, `0 d`, `1 d`. */
export const dayText = (n: number) => `${n} d`;
