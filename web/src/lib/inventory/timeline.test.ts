import { describe, expect, it } from 'vitest';
import { addDays, daysBetween, ticks } from './timeline';

// BOM-09: the build timeline's dates and marks.
describe('build timeline dates', () => {
  it('counts days across months and years', () => {
    expect(daysBetween('2026-12-14', '2027-01-01')).toBe(18);
    expect(addDays('2026-12-28', 4)).toBe('2027-01-01');
    expect(addDays('2028-02-28', 1)).toBe('2028-02-29');
  });

  it('puts about six marks along the span, the end clear of the last one', () => {
    expect(ticks(0)).toEqual([0]);
    expect(ticks(1)).toEqual([0, 1]);
    expect(ticks(5)).toEqual([0, 1, 2, 3, 4, 5]);
    expect(ticks(10)).toEqual([0, 2, 4, 6, 8, 10]);
    // 18 days: weekly, but 14 is too close to the end's label.
    expect(ticks(18)).toEqual([0, 7, 18]);
    expect(ticks(21)).toEqual([0, 7, 14, 21]);
    expect(ticks(60).length).toBeLessThanOrEqual(7);
  });
});
