import { describe, expect, it } from 'vitest';
import { keyBetween, keysBetween } from './order';

describe('order keys (EDIT-03)', () => {
  it('matches the server’s sequential keys', () => {
    // procedures-core order::sequential_keys: a0, a1, … a9, aA … az, b00
    const keys = keysBetween(null, null, 63);
    expect(keys.slice(0, 3)).toEqual(['a0', 'a1', 'a2']);
    expect(keys[10]).toBe('aA');
    expect(keys[61]).toBe('az');
    expect(keys[62]).toBe('b00');
  });

  it('always finds a key strictly between two keys', () => {
    let lo: string | null = null;
    let hi: string | null = 'a1';
    for (let i = 0; i < 200; i++) {
      const k = keyBetween(lo, hi);
      if (lo !== null) expect(k > lo).toBe(true);
      if (hi !== null) expect(k < hi).toBe(true);
      if (i % 2) lo = k;
      else hi = k;
    }
  });

  it('inserts before the first key', () => {
    const k = keyBetween(null, 'a0');
    expect(k < 'a0').toBe(true);
  });
});
