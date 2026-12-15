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

export interface CalDay {
  /** Days from today. */
  i: number;
  date: string;
  /** Day of the month. */
  dom: number;
  /** 0 = Sunday … 6 = Saturday. */
  dow: number;
}

/** `n` calendar days from `today`, today first. */
export function calendarDays(today: string, n: number): CalDay[] {
  return Array.from({ length: Math.max(1, n) }, (_, i) => {
    const date = addDays(today, i);
    const t = new Date(utc(date));
    return { i, date, dom: t.getUTCDate(), dow: t.getUTCDay() };
  });
}

/** The months those days fall in: where each starts (a day index), how many days it has here,
 * and its name (`Jan`, `Jan 2028` when it isn't `thisYear`; the long name when `long`). */
export function monthSpans(days: CalDay[], thisYear = new Date().getFullYear(), long = false): { from: number; n: number; name: string; short: string }[] {
  const out: { from: number; n: number; name: string; short: string }[] = [];
  for (const d of days) {
    if (out.length && d.dom !== 1) {
      out[out.length - 1]!.n++;
      continue;
    }
    const t = new Date(utc(d.date));
    const name = t.toLocaleDateString(undefined, { month: long ? 'long' : 'short', timeZone: 'UTC', ...(t.getUTCFullYear() !== thisYear ? { year: 'numeric' } : {}) });
    const short = t.toLocaleDateString(undefined, { month: 'short', timeZone: 'UTC' });
    out.push({ from: d.i, n: 1, name, short });
  }
  return out;
}

/** Which days get their number written under the axis, for days `dayW` px wide: every day when
 * there's room, else every other, else Mondays only. Today and the finish always do. */
export function numbered(d: CalDay, dayW: number, last: number): boolean {
  if (d.i === 0 || d.i === last) return true;
  // Keep the finish's number clear of the one before it.
  const near = d.i < last && (last - d.i) * dayW < 26;
  if (near) return false;
  if (dayW >= 20) return true;
  if (dayW >= 13) return d.i % 2 === 0 && d.i > 1;
  return d.dow === 1 && d.i * dayW >= 26;
}

/** `Mon, Jan 23`, with the year when it isn't `thisYear`. */
export function longDate(d: string, thisYear = new Date().getFullYear()): string {
  const t = new Date(utc(d));
  return t.toLocaleDateString(undefined, { weekday: 'short', month: 'short', day: 'numeric', timeZone: 'UTC', ...(t.getUTCFullYear() !== thisYear ? { year: 'numeric' } : {}) });
}

/** `3 d`, `0 d`, `1 d`. */
export const dayText = (n: number) => `${n} d`;
