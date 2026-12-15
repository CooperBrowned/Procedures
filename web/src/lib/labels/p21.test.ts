import { describe, expect, it } from 'vitest';
import type { LabelData } from './layout';
import { HEAD_DOTS, headBitmap, LABEL_DOTS, labelDots, printJob, qrPlacement, statusProblem, textLines, type Dots } from './p21';
import { qrMatrix } from './qr';

const blank = (): Dots => Array.from({ length: HEAD_DOTS }, () => Array<boolean>(LABEL_DOTS).fill(false));
const label: LabelData = {
  kind: 'item',
  id: 'i1',
  url: 'https://procedures.rockets.wiki/q/ab3k9mzt',
  ipn: 'S00042B',
  code: 'SN12',
  name: 'Igniter harness assembly',
  category: '27EPW',
};

describe('LBL-06 Nelko P21', () => {
  it('packs 96 dots a row, 320 rows, 1 = white, turned a quarter clockwise', () => {
    const d = blank();
    d[0]![0] = true; // label's top-left corner
    d[HEAD_DOTS - 1]![LABEL_DOTS - 1] = true; // bottom-right corner
    const b = headBitmap(d);
    expect(b).toHaveLength(12 * 320);
    // Top-left of the label is the last dot of the head's first row; bottom-right is the first
    // dot of its last row.
    expect(b[11]).toBe(0xfe);
    expect(b[319 * 12]).toBe(0x7f);
    expect([...b].filter((x) => x !== 0xff)).toHaveLength(2);
  });

  it('a job is SIZE, GAP, DENSITY, CLS, BITMAP with the dots, then PRINT', () => {
    const job = printJob(new Uint8Array(3840).fill(0xff), 22, 1);
    const text = new TextDecoder('latin1').decode(job);
    expect(text.startsWith('\r\nSIZE 14 mm,40 mm\r\nGAP 5 mm,0 mm\r\nDIRECTION 1,1\r\nDENSITY 15\r\nCLS\r\nBITMAP 0,0,12,320,1,')).toBe(true);
    expect(text.endsWith('\r\nPRINT 1\r\n')).toBe(true);
    const head = text.indexOf(',1,') + 3;
    expect(job.length - head - '\r\nPRINT 1\r\n'.length).toBe(3840);
    expect(new TextDecoder().decode(printJob(new Uint8Array(3840), 0))).toContain('DENSITY 1\r\n');
  });

  it('draws the QR module by module, 3 dots each, inside the head', () => {
    const m = qrMatrix(label.url);
    const q = qrPlacement(m.length);
    expect(q.cell).toBeGreaterThanOrEqual(3);
    expect(q.y + q.side).toBeLessThanOrEqual(HEAD_DOTS);
    const d = labelDots(label, () => blank());
    for (let r = 0; r < m.length; r++) {
      for (let c = 0; c < m.length; c++) {
        for (const [dy, dx] of [[0, 0], [q.cell - 1, q.cell - 1]] as const) expect(d[q.y + r * q.cell + dy]![q.x + c * q.cell + dx]).toBe(m[r]![c]);
      }
    }
  });

  it('LBL-02 says the IPN and the serial together, big, then category and name', () => {
    const lines = textLines(label);
    expect(lines.map((l) => l.text)).toEqual(['S00042B SN12', '27EPW · Igniter harness assembly']);
    // The line that looks it up is bold, bigger than the rest and never cut; the name may wrap.
    expect(lines.map((l) => [l.bold, l.size > 16, l.keep, l.wrap])).toEqual([
      [true, true, true, false],
      [false, false, false, true],
    ]);
    expect(lines.some((l) => /Rev/.test(l.text))).toBe(false);
    // A raw piece: its size on a line of its own, never cut, then its own name. The name wraps
    // only into room those leave.
    const raw = textLines({ ...label, ipn: 'M00003', code: 'LT1', name: '6061 Rectangular Bar', dims: '1.000×2.000×4.000 in', piece: 'CNC Block Stock' });
    expect(raw.map((l) => [l.text, l.keep, l.wrap])).toEqual([
      ['M00003 LT1', true, false],
      ['27EPW · 6061 Rectangular Bar', false, true],
      ['1.000×2.000×4.000 in', true, false],
      ['CNC Block Stock', false, false],
    ]);
    // A part label has no code; a location has no IPN.
    expect(textLines({ ...label, code: null }).map((l) => l.text)).toEqual(['S00042B', '27EPW · Igniter harness assembly']);
    expect(textLines({ ...label, ipn: '', code: null, extra: null }).map((l) => l.text)).toEqual(['Igniter harness assembly']);
  });

  it('turns status bytes into words', () => {
    expect(statusProblem(0)).toBeNull();
    expect(statusProblem(1)).toMatch(/lid/);
    expect(statusProblem(4)).toMatch(/out of labels/);
    expect(statusProblem(0x40)).toMatch(/status 64/);
    expect(statusProblem(0x20)).toMatch(/busy/);
  });
});
