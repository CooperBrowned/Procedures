// LBL-03: 3D text labels (IPN, code, name; no QR) as STL and 3MF, made in the browser. The
// dot-matrix text stands on the build plate, `thickness` mm tall, at a 4 mm cap height; scale
// it in the slicer. Each dot is a closed box face-joined to its neighbours, so the mesh is
// closed and consistently wound.
import { strToU8, zipSync } from 'fflate';
import { glyph, GLYPH_H, GLYPH_W, spell } from './font5x7';
import { labelLines, type LabelText } from './layout';

export const CAP_HEIGHT = 4; // mm [ASSUMED] smallest legible for a 0.4 mm nozzle
const DOT = CAP_HEIGHT / GLYPH_H;
const ADV = GLYPH_W + 1; // dots per character
const LINE = GLYPH_H + 4; // dots per line
const MAX_CHARS = 32;

export type Vec = [number, number, number];
export type Tri = [Vec, Vec, Vec];

/** The text lines of a label, as the printed one has them (`labelLines`, LBL-02) less where it
 * came from: a name that runs long wraps once, then everything is cut to a printable length. */
export function textLines(l: LabelText): string[] {
  const cut = (s: string) => (s.length > MAX_CHARS ? `${s.slice(0, MAX_CHARS - 1)}~` : s);
  const out: string[] = [];
  for (const ln of labelLines({ ...l, detail: null })) {
    let s = spell(ln.text.trim());
    if (ln.wrap && s.length > MAX_CHARS) {
      const at = s.lastIndexOf(' ', MAX_CHARS);
      if (at > MAX_CHARS / 2) {
        out.push(s.slice(0, at));
        s = s.slice(at + 1);
      }
    }
    out.push(cut(s));
  }
  return out.filter(Boolean);
}

/** Lit dots of the lines, x right and y up, in dots. */
export function dots(lines: string[]): Set<string> {
  const on = new Set<string>();
  lines.forEach((text, li) => {
    const top = (lines.length - li) * LINE - (LINE - GLYPH_H);
    [...text].forEach((ch, ci) => {
      glyph(ch).forEach((col, cx) => {
        for (let row = 0; row < GLYPH_H; row++) if (col & (1 << row)) on.add(`${ci * ADV + cx},${top - 1 - row}`);
      });
    });
  });
  return on;
}

/** Triangles of the extruded dots: tops, bottoms, and sides only where a neighbour is empty. */
export function triangles(on: Set<string>, thickness: number): Tri[] {
  const tris: Tri[] = [];
  const z0 = 0;
  const z1 = thickness;
  const quad = (a: Vec, b: Vec, c: Vec, d: Vec) => tris.push([a, b, c], [a, c, d]);
  for (const key of on) {
    const [i, j] = key.split(',').map(Number) as [number, number];
    const x0 = i * DOT;
    const x1 = (i + 1) * DOT;
    const y0 = j * DOT;
    const y1 = (j + 1) * DOT;
    quad([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]); // top, facing +z
    quad([x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]); // bottom, facing -z
    if (!on.has(`${i},${j - 1}`)) quad([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]); // -y
    if (!on.has(`${i},${j + 1}`)) quad([x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]); // +y
    if (!on.has(`${i - 1},${j}`)) quad([x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]); // -x
    if (!on.has(`${i + 1},${j}`)) quad([x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]); // +x
  }
  return tris;
}

/** Several labels' text, one block under another. */
export function labelMesh(labels: LabelText[], thickness: number): Tri[] {
  const all = new Set<string>();
  let base = 0;
  for (const l of [...labels].reverse()) {
    const lines = textLines(l);
    for (const k of dots(lines)) {
      const [i, j] = k.split(',').map(Number) as [number, number];
      all.add(`${i},${j + base}`);
    }
    base += lines.length * LINE + LINE;
  }
  return triangles(all, thickness);
}

/** Binary STL. */
export function toStl(tris: Tri[]): Uint8Array {
  const buf = new ArrayBuffer(84 + tris.length * 50);
  const v = new DataView(buf);
  const head = 'Procedures 3D text label';
  for (let i = 0; i < head.length; i++) v.setUint8(i, head.charCodeAt(i));
  v.setUint32(80, tris.length, true);
  let o = 84;
  for (const t of tris) {
    const [a, b, c] = t;
    const u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    const w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    const nx = u[1]! * w[2]! - u[2]! * w[1]!;
    const ny = u[2]! * w[0]! - u[0]! * w[2]!;
    const nz = u[0]! * w[1]! - u[1]! * w[0]!;
    const len = Math.hypot(nx, ny, nz) || 1;
    for (const x of [nx / len, ny / len, nz / len, ...a, ...b, ...c]) {
      v.setFloat32(o, x, true);
      o += 4;
    }
    v.setUint16(o, 0, true);
    o += 2;
  }
  return new Uint8Array(buf);
}

const f = (x: number) => (Math.round(x * 10000) / 10000).toString();

/** 3MF: the same mesh with shared vertices, zipped with the package parts slicers expect. */
export function to3mf(tris: Tri[]): Uint8Array {
  const index = new Map<string, number>();
  const verts: string[] = [];
  const id = (p: Vec) => {
    const k = `${f(p[0])} ${f(p[1])} ${f(p[2])}`;
    let i = index.get(k);
    if (i === undefined) {
      i = verts.length;
      index.set(k, i);
      verts.push(`<vertex x="${f(p[0])}" y="${f(p[1])}" z="${f(p[2])}"/>`);
    }
    return i;
  };
  const faces = tris.map((t) => `<triangle v1="${id(t[0])}" v2="${id(t[1])}" v3="${id(t[2])}"/>`);
  const model = `<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xml:lang="en-US" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
<resources><object id="1" type="model" name="Label"><mesh><vertices>${verts.join('')}</vertices><triangles>${faces.join('')}</triangles></mesh></object></resources>
<build><item objectid="1"/></build>
</model>
`;
  return zipSync(
    {
      '[Content_Types].xml': strToU8(
        '<?xml version="1.0" encoding="UTF-8"?>\n<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>',
      ),
      '_rels/.rels': strToU8(
        '<?xml version="1.0" encoding="UTF-8"?>\n<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Target="/3D/3dmodel.model" Id="rel0" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>',
      ),
      '3D/3dmodel.model': strToU8(model),
    },
    { level: 6 },
  );
}
