// LBL-02: label layout. One drawing (rectangles and text, in mm from the top left) is turned into
// SVG, PNG and PDF, so every format shows the same thing.
import { qrMatrix, qrRuns } from './qr';

export interface LabelData {
  kind: 'part' | 'item' | 'location';
  id: string;
  /** The short link the QR code opens (LBL-01). */
  url: string;
  /** The part number, which carries the revision (`S_00012_A`), so no revision line is printed. */
  ipn: string;
  /** What tells this one apart from others with the same IPN: a serial, lot or piece (`SN1`,
   * `LT3-1`). IPN and code are what's needed to look it up, so each gets a line of its own. */
  code?: string | null;
  name: string;
  /** Nice to have, under those: the category or filing (`27CAS`), a piece's own name and size;
   * a location's path. */
  extra?: string | null;
  /** A last small line where there's room: a raw piece's supplier and date received (RAW-07). */
  detail?: string | null;
}

/** What a page knows about a record; the short link is added when the label is made. */
export type LabelRecord = Omit<LabelData, 'url'>;

export type SizeId = 'dk62' | 'dk29x90' | 'avery5160' | 'p21';

export interface Size {
  id: SizeId;
  title: string;
  /** One label, mm. */
  w: number;
  h: number;
  /** Sheets: the page and where each label sits on it. Rolls have none: one label per page. */
  sheet?: { w: number; h: number; cols: number; rows: number; left: number; top: number; dx: number; dy: number };
}

// [ASSUMED sizes] (LBL-02): Brother DK-22205 62 mm continuous cut at 29 mm, DK-11201 29 × 90 mm,
// and Avery 5160 (2⅝" × 1", 30 to a US Letter sheet). The Nelko P21's 14 × 40 mm label has 12 mm
// the head can reach (LBL-06); its own printing draws on the printer's dots (`p21.ts`).
// The P21 comes first: it's the team's printer, and the default (LBL-06).
export const SIZES: Size[] = [
  { id: 'p21', title: 'Nelko P21 (14 × 40 mm)', w: 40, h: 12 },
  { id: 'dk62', title: 'Brother 62 mm continuous (62 × 29 mm)', w: 62, h: 29 },
  { id: 'dk29x90', title: 'Brother 29 × 90 mm', w: 90, h: 29 },
  {
    id: 'avery5160',
    title: 'Avery 5160 sheet (30 per page)',
    w: 66.675,
    h: 25.4,
    sheet: { w: 215.9, h: 279.4, cols: 3, rows: 10, left: 4.7625, top: 12.7, dx: 69.85, dy: 25.4 },
  },
];

export const sizeOf = (id: SizeId) => SIZES.find((s) => s.id === id)!;

export type Shape =
  | { t: 'rect'; x: number; y: number; w: number; h: number }
  | { t: 'text'; x: number; y: number; size: number; bold: boolean; mono: boolean; text: string };

export interface Page {
  w: number;
  h: number;
  shapes: Shape[];
}

/** Average Helvetica advance as a share of the font size: enough to keep text inside the label. */
const ADVANCE = 0.56;
const MONO_ADVANCE = 0.6; // Courier is exactly 0.6 em

function fit(text: string, size: number, width: number, mono = false): string {
  const max = Math.max(1, Math.floor(width / (size * (mono ? MONO_ADVANCE : ADVANCE))));
  return text.length <= max ? text : `${text.slice(0, max - 1)}…`;
}

/** Split into at most `lines` lines of `width` mm, breaking at spaces where it can. */
function wrap(text: string, size: number, width: number, lines: number): string[] {
  const max = Math.max(1, Math.floor(width / (size * ADVANCE)));
  const out: string[] = [];
  let rest = text.trim();
  while (rest && out.length < lines) {
    if (rest.length <= max) {
      out.push(rest);
      rest = '';
      break;
    }
    const cut = rest.lastIndexOf(' ', max);
    const at = cut > max / 2 ? cut : max;
    out.push(rest.slice(0, at).trim());
    rest = rest.slice(at).trim();
  }
  if (rest && out.length) out[out.length - 1] = fit(`${out[out.length - 1]} ${rest}`, size, width);
  return out;
}

function qrShapes(url: string, x: number, y: number, side: number): Shape[] {
  const m = qrMatrix(url);
  const quiet = 2; // modules of margin inside `side`
  const cell = side / (m.length + quiet * 2);
  return qrRuns(m).map((r) => ({ t: 'rect' as const, x: x + (r.x + quiet) * cell, y: y + (r.y + quiet) * cell, w: r.w * cell, h: cell }));
}

/** One label at (x, y): QR on the left; on the right the IPN and code, then the nice-to-haves. */
export function labelShapes(l: LabelData, size: Size, x = 0, y = 0, qr = true): Shape[] {
  const pad = Math.min(2, size.h * 0.08);
  const side = qr ? size.h - pad * 2 : 0;
  const tx = x + pad + (qr ? side + pad : 0);
  const tw = size.w - (tx - x) - pad;
  const scale = size.h / 29;
  const big = 4.2 * scale;
  const small = 3 * scale;
  const shapes: Shape[] = qr ? qrShapes(l.url, x + pad, y + pad, side) : [];
  let cy = y + pad + big;
  const line = (text: string, s: number, bold: boolean, mono: boolean) => {
    shapes.push({ t: 'text', x: tx, y: cy, size: s, bold, mono, text: fit(text, s, tw, mono) });
    cy += s * 1.3;
  };
  // The IPN is what people read off a shelf: shrink it to fit rather than cut it.
  const shrink = (t: string, s: number) => Math.max(small * 0.8, Math.min(s, tw / (t.length * MONO_ADVANCE)));
  if (l.ipn) line(l.ipn, shrink(l.ipn, big), true, true);
  else line(l.name, big, true, false);
  if (l.code) line(l.code, shrink(l.code, big * 0.85), true, true);
  if (l.extra) line(l.extra, small, false, false);
  // The name gets whatever lines are left, up to two (one when there's a detail line after it).
  const room = Math.floor((y + size.h - pad - cy) / (small * 1.3)) + 1;
  const detail = l.detail && room >= 2 ? l.detail : null;
  if (l.ipn) for (const w of wrap(l.name, small, tw, Math.max(1, Math.min(detail ? 1 : 2, room - (detail ? 1 : 0))))) line(w, small, false, false);
  if (detail) line(detail, small * 0.9, false, false);
  return shapes;
}

/** Labels laid out as pages: rolls get one page per label, sheets fill row by row. */
export function pages(labels: LabelData[], size: Size, qr = true): Page[] {
  const s = size.sheet;
  if (!s) return labels.map((l) => ({ w: size.w, h: size.h, shapes: labelShapes(l, size, 0, 0, qr) }));
  const per = s.cols * s.rows;
  const out: Page[] = [];
  labels.forEach((l, i) => {
    if (i % per === 0) out.push({ w: s.w, h: s.h, shapes: [] });
    const k = i % per;
    const page = out[out.length - 1]!;
    page.shapes.push(...labelShapes(l, size, s.left + (k % s.cols) * s.dx, s.top + Math.floor(k / s.cols) * s.dy, qr));
  });
  return out;
}

/** A QR code alone, for printing at any size (LBL-02 QR-only). */
export function qrOnlyPage(url: string, side = 30): Page {
  return { w: side, h: side, shapes: qrShapes(url, 0, 0, side) };
}

// ---- SVG --------------------------------------------------------------------------------------

const esc = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const r3 = (n: number) => Math.round(n * 1000) / 1000;
const FONT = 'Helvetica, Arial, sans-serif';
const MONO = '"Courier New", Courier, monospace';

function svgBody(p: Page, dy = 0): string {
  const rects = p.shapes
    .filter((s): s is Extract<Shape, { t: 'rect' }> => s.t === 'rect')
    .map((s) => `M${r3(s.x)} ${r3(s.y + dy)}h${r3(s.w)}v${r3(s.h)}h${r3(-s.w)}z`)
    .join('');
  const texts = p.shapes
    .filter((s): s is Extract<Shape, { t: 'text' }> => s.t === 'text')
    .map(
      (s) =>
        `<text x="${r3(s.x)}" y="${r3(s.y + dy)}" font-family='${s.mono ? MONO : FONT}' font-size="${r3(s.size)}"${s.bold ? ' font-weight="bold"' : ''}>${esc(s.text)}</text>`,
    )
    .join('');
  return `${rects ? `<path d="${rects}" fill="#000"/>` : ''}${texts}`;
}

/** Pages stacked top to bottom with a gap, as one SVG (mm units). */
export function toSvg(ps: Page[]): string {
  const gap = ps.length > 1 ? 4 : 0;
  const w = Math.max(...ps.map((p) => p.w));
  const h = ps.reduce((t, p) => t + p.h, 0) + gap * (ps.length - 1);
  let y = 0;
  const body = ps
    .map((p) => {
      const out = `<rect x="0" y="${r3(y)}" width="${r3(p.w)}" height="${r3(p.h)}" fill="#fff"/>${svgBody(p, y)}`;
      y += p.h + gap;
      return out;
    })
    .join('');
  return `<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" width="${r3(w)}mm" height="${r3(h)}mm" viewBox="0 0 ${r3(w)} ${r3(h)}">${body}</svg>\n`;
}

/** LBL-02 .txt: IPN, code, name and the rest, tab-separated, one label per line. */
export function toText(labels: LabelData[]): string {
  return labels.map((l) => [l.ipn, l.code ?? '', l.name, l.extra ?? '', ...(l.detail ? [l.detail] : [])].map((x) => x.replace(/[\t\r\n]+/g, ' ')).join('\t')).join('\n') + '\n';
}
