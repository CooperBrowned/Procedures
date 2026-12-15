import { describe, expect, it } from 'vitest';
import { addDays, calendarDays, daysBetween, monthSpans, numbered } from './timeline';

// BOM-09: the build timeline's dates and marks.
describe('build timeline dates', () => {
  it('counts days across months and years', () => {
    expect(daysBetween('2026-12-14', '2027-01-01')).toBe(18);
    expect(addDays('2026-12-28', 4)).toBe('2027-01-01');
    expect(addDays('2028-02-28', 1)).toBe('2028-02-29');
  });

  it('lays out calendar days and the months they fall in', () => {
    const days = calendarDays('2026-12-28', 7);
    expect(days.map((d) => d.dom)).toEqual([28, 29, 30, 31, 1, 2, 3]);
    expect(days[0]!.dow).toBe(1); // a Monday
    expect(monthSpans(days, 2026).map((m) => [m.from, m.n])).toEqual([[0, 4], [4, 3]]);
    expect(monthSpans(days, 2026)[1]!.name).toMatch(/2027/);
  });

  it('numbers every day when there is room, fewer when there is not, today and the finish always', () => {
    const days = calendarDays('2026-12-14', 30);
    const shown = (w: number) => days.filter((d) => numbered(d, w, 29)).map((d) => d.i);
    expect(shown(24)).toHaveLength(29); // all but the one crowding the finish
    expect(shown(14)).toEqual([0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26, 29]);
    // Narrow: Mondays (Dec 14 is one), today and the finish.
    expect(shown(8)).toEqual([0, 7, 14, 21, 29]);
  });
});
