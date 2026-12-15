import { unzipSync, strFromU8 } from 'fflate';
import jsQR from 'jsqr';
import { describe, expect, it } from 'vitest';
import { labelShapes, pages, qrOnlyPage, sizeOf, toSvg, toText, type LabelData } from './layout';
import { glyph } from './font5x7';
import { CAP_HEIGHT, dots, labelMesh, textLines, to3mf, toStl, triangles, type Tri } from './mesh';
import { toPdf } from './pdf';
import { qrMatrix } from './qr';

const label: LabelData = {
  kind: 'item',
  id: 'x',
  url: 'https://procedures.example.test/q/ab3k9mzt',
  ipn: 'S00002A',
  code: 'SN1',
  name: 'Battery pack <4S> & harness',
  category: '27EPW',
};

describe('labels (LBL-01..03)', () => {
  it('LBL-01 the QR code decodes back to the short link', () => {
    const m = qrMatrix(label.url);
    const scale = 4;
    const quiet = 4;
    const side = (m.length + quiet * 2) * scale;
    const px = new Uint8ClampedArray(side * side * 4).fill(255);
    m.forEach((row, y) =>
      row.forEach((dark, x) => {
        if (!dark) return;
        for (let dy = 0; dy < scale; dy++)
          for (let dx = 0; dx < scale; dx++) {
            const o = (((y + quiet) * scale + dy) * side + (x + quiet) * scale + dx) * 4;
            px[o] = px[o + 1] = px[o + 2] = 0;
          }
      }),
    );
    expect(jsQR(px, side, side)?.data).toBe(label.url);
  });

  it('LBL-02 SVG, PDF and text show the IPN, the serial and the rest at the label size', () => {
    const size = sizeOf('dk62');
    const svg = toSvg(pages([label], size));
    expect(svg).toContain('width="62mm" height="29mm"');
    // IPN and serial together on the first line, then category and name.
    expect(svg).toContain('>S00002A SN1<');
    expect(svg).toContain('>27EPW · Battery');
    expect(svg).not.toContain('Rev ');
    expect(svg).toContain('&lt;4S&gt;');
    expect(svg).toContain('&amp;<');
    expect(svg).toContain('>harness<');
    expect(svg).not.toContain('<4S>');
    // Everything stays inside the label.
    for (const s of labelShapes(label, size)) {
      expect(s.x).toBeGreaterThanOrEqual(0);
      expect(s.y).toBeLessThanOrEqual(29);
      if (s.t === 'rect') expect(s.x + s.w).toBeLessThanOrEqual(62);
    }

    const pdf = strFromU8(toPdf(pages([label, { ...label, code: 'SN2' }], size)));
    expect(pdf.startsWith('%PDF-1.4\n')).toBe(true);
    expect(pdf).toContain('/Count 2');
    expect(pdf).toContain('/MediaBox [0 0 175.748 82.205]');
    // Every cross-reference entry points at its object.
    const xref = Number(pdf.match(/startxref\n(\d+)/)![1]);
    const entries = pdf.slice(xref).split('\n').slice(3).filter((l) => / n $/.test(l));
    entries.forEach((e, i) => expect(pdf.slice(Number(e.slice(0, 10)), Number(e.slice(0, 10)) + 12)).toMatch(new RegExp(`^${i + 1} 0 obj`)));

    expect(toText([label])).toBe('S00002A\tSN1\tBattery pack <4S> & harness\t27EPW\n');
    expect(toSvg([qrOnlyPage(label.url)])).toContain('width="30mm"');
  });

  it('LBL-02 a sheet holds 30 labels a page', () => {
    const many = Array.from({ length: 31 }, (_, i) => ({ ...label, code: `SN${i + 1}` }));
    const ps = pages(many, sizeOf('avery5160'));
    expect(ps).toHaveLength(2);
    expect(ps[0]!.w).toBeCloseTo(215.9);
    const texts = ps[1]!.shapes.filter((s) => s.t === 'text').map((s) => (s.t === 'text' ? s.text : ''));
    expect(texts).toContain('S00002A SN31');
  });

  it('LBL-03 3D text is a closed mesh at 4 mm cap height and the chosen thickness', () => {
    // The printed label's lines: IPN and code together, then category and name (wrapped once).
    expect(textLines(label)).toEqual(['S00002A SN1', '27EPW · Battery pack <4S> &', 'harness']);
    // A raw piece: its size and name; separators, sizes and fractions all drawable, nothing as '?'.
    const raw = textLines({ ipn: 'M00003', code: 'LT1', name: '6061 Plate ¼ in', category: '27TML', dims: 'Ø1.000×0.065w×12.000 in', piece: 'CNC Block Stock' });
    expect(raw).toEqual(['M00003 LT1', '27TML · 6061 Plate 1/4 in', 'Ø1.000×0.065w×12.000 in', 'CNC Block Stock']);
    expect(raw.join('')).not.toMatch(/[?]/);
    for (const ch of raw.join('')) expect(glyph(ch), ch).not.toEqual(glyph('?'));
    const one = triangles(dots(['H']), 0.2);
    const zs = one.flatMap((t) => t.map((p) => p[2]));
    const ys = one.flatMap((t) => t.map((p) => p[1]));
    expect(Math.max(...zs)).toBeCloseTo(0.2);
    expect(Math.min(...zs)).toBe(0);
    expect(Math.max(...ys) - Math.min(...ys)).toBeCloseTo(CAP_HEIGHT);

    const tris = labelMesh([label, { ...label, code: 'SN2' }], 0.1);
    // Closed and consistently wound: every directed edge has its reverse, as often.
    const edges = new Map<string, number>();
    const key = (a: number[], b: number[]) => `${a.map((x) => x.toFixed(4))}|${b.map((x) => x.toFixed(4))}`;
    for (const t of tris as Tri[])
      for (let k = 0; k < 3; k++) {
        const a = t[k]!;
        const b = t[(k + 1) % 3]!;
        edges.set(key(a, b), (edges.get(key(a, b)) ?? 0) + 1);
      }
    for (const [e, count] of edges) {
      const [a, b] = e.split('|');
      expect(edges.get(`${b}|${a}`), e).toBe(count);
    }

    const stl = toStl(tris);
    expect(stl.length).toBe(84 + 50 * tris.length);
    expect(new DataView(stl.buffer).getUint32(80, true)).toBe(tris.length);
    const files = unzipSync(to3mf(tris));
    expect(Object.keys(files).sort()).toEqual(['3D/3dmodel.model', '[Content_Types].xml', '_rels/.rels']);
    const model = strFromU8(files['3D/3dmodel.model']!);
    expect(model.match(/<triangle /g)).toHaveLength(tris.length);
    expect(model).toContain('unit="millimeter"');
  });
});
