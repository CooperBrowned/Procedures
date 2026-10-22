import { describe, expect, it } from 'vitest';
import { matchPath } from './paths';

describe('matchPath (SHR-04 URLs)', () => {
  it('matches revision URLs', () => {
    expect(matchPath('/p/:procId/rev/:letter', '/p/abc/rev/C')).toEqual({ procId: 'abc', letter: 'C' });
  });
  it('rejects mismatches', () => {
    expect(matchPath('/r/:runId', '/p/abc')).toBeNull();
    expect(matchPath('/r/:runId', '/r/abc/extra')).toBeNull();
  });
  it('decodes params', () => {
    expect(matchPath('/r/:runId', '/r/a%20b')).toEqual({ runId: 'a b' });
  });
});
