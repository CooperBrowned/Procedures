import { describe, expect, it } from 'vitest';
import { amountText, grams, hasContainers, shiftDecimal, splitQty, spoolsText, unitMoney } from './api';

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

describe('RAW-17 filament in spools, RAW-15/18 containers', () => {
  it('raw_17_filament_reads_in_spools_with_its_mass', () => {
    expect(spoolsText('2400', 1000)).toBe('2.4 spools (2.4 kg)');
    expect(spoolsText('1000', 1000)).toBe('1 spool (1 kg)');
    expect(spoolsText('375', 750)).toBe('0.5 spools (375 g)');
    expect(amountText('3000', 'g', { form: 'filament', spool_g: '750' })).toBe('4 spools (3 kg)');
    expect(amountText('3000', 'g', { form: 'filament', factors: { spool_mass: null } })).toBe('3 spools (3 kg)');
    expect(amountText('600', 'g', { form: 'liquid' })).toBe('600 g');
    expect(amountText('12', 'ea', { form: 'count' })).toBe('12');
  });
  it('raw_15_18_which_materials_come_in_containers', () => {
    expect(hasContainers({ kind: 'raw', form: 'liquid', tracking: 'lot' })).toBe(true);
    expect(hasContainers({ kind: 'raw', form: 'filament', tracking: 'lot' })).toBe(true);
    expect(hasContainers({ kind: 'raw', form: 'filament', tracking: 'none' })).toBe(false);
    expect(hasContainers({ kind: 'raw', shape: 'round', form: 'count', tracking: 'lot' })).toBe(false);
    expect(hasContainers({ kind: 'catalogue', form: 'count', tracking: 'lot' })).toBe(false);
  });
});
