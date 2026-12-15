import { describe, expect, it } from 'vitest';
import { blankFrom, fmtLen, labelFields, sizeFixed, lenIn, outlineBox, parseLen, pieceCode, sizeFrom, sizeShort, sizeText } from './raw';

describe('raw material sizes (RAW-03)', () => {
  it('reads decimals, fractions and mixed numbers in the chosen unit, or the unit typed', () => {
    expect(parseLen('1.5', 'in')).toBe('38.1');
    expect(parseLen('1 1/2', 'in')).toBe('38.1');
    expect(parseLen('1-1/2', 'in')).toBe('38.1');
    expect(parseLen('3/8', 'in')).toBe('9.525');
    expect(parseLen('.25', 'in')).toBe('6.35');
    expect(parseLen('6', 'mm')).toBe('6');
    expect(parseLen('6 mm', 'in')).toBe('6');
    expect(parseLen('1"', 'mm')).toBe('25.4');
    expect(parseLen('2 inches', 'mm')).toBe('50.8');
    expect(parseLen('1,5', 'mm')).toBe('1.5');
    for (const bad of ['', 'abc', '0', '-1', '1/0', '1 2', '200000 mm']) expect(parseLen(bad, 'in')).toBeNull();
  });

  it('shows decimal inches with mm in brackets, and converts for inputs', () => {
    expect(fmtLen('38.1')).toBe('1.500 in (38.10 mm)');
    expect(fmtLen('3.175')).toBe('0.125 in (3.18 mm)');
    expect(lenIn('38.1', 'in')).toBe('1.5');
    expect(lenIn('9.525', 'in')).toBe('0.375');
    expect(lenIn('38.1', 'mm')).toBe('38.1');
  });

  it('builds sizes and blanks from dimensions, and describes them', () => {
    expect(sizeFrom('round', { l: '914.4', d: null })).toBeNull();
    const rod = sizeFrom('round', { l: '914.4', d: '25.4' })!;
    expect(sizeText(rod)).toBe('Ø\u00a01.000 × 36.000 in (Ø\u00a025.40 × 914.40 mm)');
    expect(sizeShort(rod)).toBe('Ø1 × 36 in');
    const plate = sizeFrom('plate', { l: '304.8', w: '203.2', t: '6.35' })!;
    expect(plate).toEqual({ shape: 'plate', t: '6.35', outline: [{ x: '0', y: '0', w: '304.8', h: '203.2' }] });
    expect(sizeShort(plate)).toBe('12 × 8 × 0.25 in');
    expect(blankFrom('tube', { l: '100', od: '25.4', wall: '1.65' })).toEqual({ shape: 'tube', l: '100', od: '25.4', wall: '1.65' });
    // An L-shaped rest, still in the old piece's coordinates.
    const l = { shape: 'sheet' as const, outline: [{ x: '79.375', y: '0', w: '225.425', h: '203.2' }, { x: '0', y: '104.775', w: '79.375', h: '98.425' }] };
    expect(outlineBox(l.outline)).toMatchObject({ l: 304.8, w: 203.2, rect: false });
    expect(sizeShort(l)).toBe('L 12 × 8 in');
  });

  it('names a piece LT3-1 and labels it with its size (RAW-06/07); the code has its own line (LBL-02)', () => {
    expect(pieceCode({ serial: null, lot: 'LT3', piece: 1 })).toBe('LT3-1');
    expect(pieceCode({ serial: null, lot: 'LT3' })).toBe('LT3');
    // Sizes print at fixed decimals, so a shape's size line is always as wide: cut sides to two,
    // a thickness, OD or wall (matched to 0.001 in) to three.
    expect(labelFields({ size: { shape: 'block', l: '50.8', w: '25.4', h: '25.4' } })).toEqual({ category: null, piece: null, dims: '2.00×1.00×1.00 in' });
    expect(labelFields({ name: ' Fin stock ', size: { shape: 'round', l: '914.4', d: '25.4' } }, '27CAS')).toEqual({ category: '27CAS', piece: 'Fin stock', dims: 'Ø1.00×36.00 in' });
    expect(sizeFixed({ shape: 'tube', l: '304.8', od: '25.4', wall: '1.651' })).toBe('Ø1.000×0.065w×12.00 in');
    expect(sizeFixed({ shape: 'plate', t: '6.35', outline: [{ x: '0', y: '0', w: '101.6', h: '50.8' }] })).toBe('4.00×2.00×0.250 in');
    expect(labelFields({}, '27CAS')).toEqual({ category: '27CAS', piece: null, dims: null });
  });
});
