import { describe, expect, it } from 'vitest';
import { checkName } from './content';

// The first-instinct review: an unnamed check showed as "Untitled" to the person running it.
describe('checkName', () => {
  it('uses the label, else the type', () => {
    expect(checkName({ label: 'Cell voltage', kind: { type: 'number' } })).toBe('Cell voltage');
    expect(checkName({ label: '  ', kind: { type: 'number' } })).toBe('Number');
    expect(checkName({ label: '', kind: { type: 'part' } })).toBe('Part used');
    expect(checkName({ label: '', kind: { type: 'image' } })).toBe('Photo');
  });
});
