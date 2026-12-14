import { describe, expect, it } from 'vitest';
import { procedureNumber, runNumber } from './numbers';

describe('procedure and run numbers (PROC-04, RUN-03b)', () => {
  it('writes them like part numbers and stock codes', () => {
    expect(procedureNumber('P00001', 'B')).toBe('P00001B');
    expect(procedureNumber(null, 'B')).toBeNull();
    expect(runNumber({ procedure_code: 'P00001', letter: 'A', number: 3 })).toBe('P00001A RN3');
    expect(runNumber({ procedure_code: 'P00001', letter: 'A', number: null })).toBe('P00001A RN?');
    expect(runNumber({ letter: 'A', number: 3 })).toBeNull();
  });
});
