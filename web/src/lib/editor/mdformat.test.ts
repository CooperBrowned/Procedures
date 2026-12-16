import { describe, expect, it } from 'vitest';
import { applyFormat, continueList } from './mdformat';

const at = (t: string, s: number, e: number, f: Parameters<typeof applyFormat>[3]) => applyFormat(t, s, e, f);

describe('Markdown shortcuts', () => {
  it('bolds, italicizes and unwraps', () => {
    expect(at('make it red', 8, 11, 'bold')).toEqual({ text: 'make it **red**', start: 10, end: 13 });
    const b = at('make it **red**', 10, 13, 'bold');
    expect(b.text).toBe('make it red');
    expect(at('a b', 2, 3, 'italic').text).toBe('a *b*');
    expect(at('x ', 2, 2, 'bold')).toEqual({ text: 'x **bold text**', start: 4, end: 13 });
    expect(at('word ', 0, 5, 'bold').text).toBe('**word** ');
  });
  it('makes links, selecting what is left to type', () => {
    const l = at('see docs', 4, 8, 'link');
    expect(l.text).toBe('see [docs](https://)');
    expect(l.text.slice(l.start, l.end)).toBe('https://');
    const u = at('https://x.test', 0, 14, 'link');
    expect(u.text).toBe('[link text](https://x.test)');
    expect(u.text.slice(u.start, u.end)).toBe('link text');
  });
  it('toggles lists on the selected lines', () => {
    expect(at('one\ntwo', 0, 7, 'bullets').text).toBe('- one\n- two');
    expect(at('- one\n- two', 0, 11, 'bullets').text).toBe('one\ntwo');
    expect(at('one\ntwo', 0, 7, 'numbers').text).toBe('1. one\n2. two');
  });
  it('continues and ends lists on Enter', () => {
    expect(continueList('- one', 5, 5)).toEqual({ text: '- one\n- ', start: 8, end: 8 });
    expect(continueList('3. three', 8, 8)?.text).toBe('3. three\n4. ');
    expect(continueList('- [x] done', 10, 10)?.text).toBe('- [x] done\n- [ ] ');
    expect(continueList('- one\n- ', 8, 8)).toEqual({ text: '- one\n', start: 6, end: 6 });
    expect(continueList('plain', 5, 5)).toBeNull();
  });
});
