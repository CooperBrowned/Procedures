// Exact decimal checks for number verifications (RUN-16), the same idea as
// procedures-core's decimal.rs: compare digit strings, never floats.

import type { VerificationKind } from './editor/content';

export const DECIMAL = /^[+-]?(\d+(\.\d*)?|\.\d+)$/;

export function compareDecimals(a: string, b: string): number {
  const norm = (s: string) => {
    let neg = s.startsWith('-');
    s = s.replace(/^[+-]/, '');
    let [i = '', f = ''] = s.split('.');
    i = i.replace(/^0+/, '') || '0';
    f = f.replace(/0+$/, '');
    if (i === '0' && f === '') neg = false;
    return { neg, i, f };
  };
  const x = norm(a);
  const y = norm(b);
  if (x.neg !== y.neg) return x.neg ? -1 : 1;
  const sign = x.neg ? -1 : 1;
  if (x.i.length !== y.i.length) return sign * (x.i.length - y.i.length);
  if (x.i !== y.i) return sign * (x.i < y.i ? -1 : 1);
  const n = Math.max(x.f.length, y.f.length);
  const fx = x.f.padEnd(n, '0');
  const fy = y.f.padEnd(n, '0');
  return fx === fy ? 0 : sign * (fx < fy ? -1 : 1);
}

/** 'in' / 'out' of the verification's range, or null when there's no range or no valid number. */
export function rangeState(kind: VerificationKind, value: string): 'in' | 'out' | null {
  const v = value.trim();
  if (kind.type !== 'number' || !DECIMAL.test(v)) return null;
  if ((kind.min && compareDecimals(v, kind.min) < 0) || (kind.max && compareDecimals(v, kind.max) > 0)) return 'out';
  return kind.min || kind.max ? 'in' : null;
}
