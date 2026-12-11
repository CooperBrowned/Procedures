import { describe, expect, it } from 'vitest';
import { grams, shiftDecimal, splitQty, unitMoney } from './api';

describe('BOM quantity helpers (BOM-01, BOM-04, UNIT-05)', () => {
  it('splits a quantity from its unit', () => {
    expect(splitQty('300 mm')).toEqual({ qty: '300', unit: 'mm' });
    expect(splitQty(' 4 ')).toEqual({ qty: '4', unit: '' });
    expect(splitQty('.5kg')).toEqual({ qty: '.5', unit: 'kg' });
    expect(splitQty('lots')).toEqual({ qty: 'lots', unit: '' });
  });

  it('shifts the decimal point exactly', () => {
    expect(shiftDecimal('0.3', 3)).toBe('300');
    expect(shiftDecimal('300', -3)).toBe('0.3');
    expect(shiftDecimal('2', -3)).toBe('0.002');
    expect(shiftDecimal('0.000123', 3)).toBe('0.123');
    expect(shiftDecimal('1.5', 0)).toBe('1.5');
    expect(shiftDecimal('-12.5', -1)).toBe('-1.25');
    expect(shiftDecimal('0.1', 3)).toBe('100');
  });

  it('formats prices and masses', () => {
    expect(unitMoney('0.092')).toBe('$0.092');
    expect(unitMoney('26')).toBe('$26.00');
    expect(unitMoney(null)).toBe('');
    expect(grams('12')).toBe('12 g');
    expect(grams('1500')).toBe('1.5 kg');
  });
});
