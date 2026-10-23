import { describe, expect, it } from 'vitest';
import { specText, type VerificationKind } from './content';

const num = (k: Partial<Extract<VerificationKind, { type: 'number' }>>): VerificationKind => ({
  type: 'number',
  min: null,
  max: null,
  target: null,
  unit: null,
  decimals: null,
  ...k,
});

describe('number verification wording', () => {
  it('RUN-16 names each limit that is set, each with the unit', () => {
    expect(specText(num({ min: '1', target: '3.8', max: '5', unit: 'g' }))).toBe('Min: 1 g · Target: 3.8 g · Max: 5 g');
    expect(specText(num({ target: '3.8', unit: 'g' }))).toBe('Target: 3.8 g');
    expect(specText(num({ min: '0', max: '10' }))).toBe('Min: 0 · Max: 10');
  });

  it('RUN-16 says just the unit when no limit is set, and nothing when nothing is', () => {
    expect(specText(num({ unit: 'g' }))).toBe('Units: g');
    expect(specText(num({}))).toBe('');
    expect(specText({ type: 'checkbox' })).toBe('');
  });
});
