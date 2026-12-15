// §30 Raw material: shapes, piece sizes and blanks (RAW-01..11). Sizes are stored in mm (as
// decimal strings, like every quantity); they're shown in decimal inches with mm in brackets, and
// typed in either (RAW-03). The geometry itself (fits, yield, cuts) is the core's, via wasm.

export type Shape = 'block' | 'plate' | 'sheet' | 'round' | 'tube';

export interface Rect {
  x: string;
  y: string;
  w: string;
  h: string;
}

export type Size =
  | { shape: 'block'; l: string; w: string; h: string }
  | { shape: 'plate'; t: string; outline: Rect[] }
  | { shape: 'sheet'; outline: Rect[] }
  | { shape: 'round'; l: string; d: string }
  | { shape: 'tube'; l: string; od: string; wall: string };

export type Blank =
  | { shape: 'block'; l: string; w: string; h: string }
  | { shape: 'plate'; l: string; w: string; t: string }
  | { shape: 'sheet'; l: string; w: string }
  | { shape: 'round'; l: string; d: string }
  | { shape: 'tube'; l: string; od: string; wall: string };

export type CutAt = { at: 'end' } | { at: 'axis'; axis: number } | { at: 'corner'; x: string; y: string; turned: boolean };

export interface Cut {
  at: CutAt;
  used: Size;
  rest: Size | null;
  rest_share: [number, number];
  used_share: [number, number];
}

export interface Dim {
  key: string;
  label: string;
}

/** RAW-01: the shapes, what each is for, and the dimensions a piece (and a blank) has. */
export const SHAPES: { value: Shape; label: string; icon: string; help: string; dims: Dim[] }[] = [
  { value: 'block', label: 'Block', icon: 'block', help: 'Bar and block stock: length × width × height. A demand fits any piece at least that big, any way round.', dims: [{ key: 'l', label: 'Length' }, { key: 'w', label: 'Width' }, { key: 'h', label: 'Height' }] },
  { value: 'plate', label: 'Plate', icon: 'plate', help: 'Plate with a fixed thickness: a demand needs exactly that thickness (¼ in won’t do for 6 mm). Cuts leave one L-shaped piece.', dims: [{ key: 'l', label: 'Length' }, { key: 'w', label: 'Width' }, { key: 't', label: 'Thickness' }] },
  { value: 'sheet', label: 'Sheet', icon: 'sheet', help: 'Sheet, cloth and film, by length × width (carbon fibre, G10, foil). Cuts leave one L-shaped piece.', dims: [{ key: 'l', label: 'Length' }, { key: 'w', label: 'Width' }] },
  { value: 'round', label: 'Round', icon: 'round', help: 'Round bar and rod: length and diameter. A demand fits any piece at least that long and thick.', dims: [{ key: 'l', label: 'Length' }, { key: 'd', label: 'Diameter' }] },
  { value: 'tube', label: 'Tube', icon: 'tube', help: 'Tube: length, outside diameter and wall. A demand needs exactly that OD and wall, and at least its length.', dims: [{ key: 'l', label: 'Length' }, { key: 'od', label: 'Outside diameter' }, { key: 'wall', label: 'Wall' }] },
];

export const shapeInfo = (s: Shape) => SHAPES.find((x) => x.value === s)!;

/** The kerf a cut takes unless the part says otherwise (RAW-04): ⅛ in. */
export const DEFAULT_KERF_MM = '3.175';

// ---- Units (RAW-03) -------------------------------------------------------------------------

export type LenUnit = 'in' | 'mm';
const UNIT_KEY = 'procedures.lenUnit';

/** What this device types lengths in: inches unless it last chose mm. */
export function lenUnit(): LenUnit {
  try {
    return localStorage.getItem(UNIT_KEY) === 'mm' ? 'mm' : 'in';
  } catch {
    return 'in';
  }
}

export function setLenUnit(u: LenUnit) {
  try {
    localStorage.setItem(UNIT_KEY, u);
  } catch {
    // Private mode: it just isn't remembered.
  }
}

/** A decimal string with at most `places` decimals and no trailing zeros. */
function dec(n: number, places: number): string {
  const s = n.toFixed(places);
  return s.includes('.') ? s.replace(/\.?0+$/, '') : s;
}

/**
 * A typed length in mm (6 decimals at most), or null. Accepts decimals, fractions and mixed
 * numbers (`1.5`, `3/8`, `1 1/2`, `1-1/2`), with an optional unit that overrides `unit`
 * (`38 mm`, `1.5 in`, `1.5"`).
 */
export function parseLen(text: string, unit: LenUnit): string | null {
  let t = text.trim().toLowerCase().replace(/,/g, '.');
  if (!t) return null;
  let u = unit;
  const m = t.match(/^(.*?)\s*(mm|millimet(?:er|re)s?|in|inch|inches|"|”)$/);
  if (m) {
    t = (m[1] ?? '').trim();
    u = (m[2] ?? '').startsWith('m') ? 'mm' : 'in';
  }
  let v: number;
  const mixed = t.match(/^(\d+)(?:\s+|-)(\d+)\/(\d+)$/);
  const frac = t.match(/^(\d+)\/(\d+)$/);
  if (mixed) v = Number(mixed[1]) + Number(mixed[2]) / Number(mixed[3]);
  else if (frac) v = Number(frac[1]) / Number(frac[2]);
  else if (/^\d*\.?\d+$|^\d+\.$/.test(t)) v = Number(t);
  else return null;
  const mm = u === 'in' ? v * 25.4 : v;
  if (!Number.isFinite(mm) || mm <= 0 || mm > 100_000) return null;
  return dec(mm, 6);
}

/** A length in mm shown in `unit`, for an input's value. */
export function lenIn(mm: string, unit: LenUnit): string {
  const n = Number(mm);
  return unit === 'in' ? dec(n / 25.4, 4) : dec(n, 3);
}

const inch = (mm: string | number) => (Number(mm) / 25.4 + 1e-9).toFixed(3);
// A nudge so halves round up (3.175 is stored as 3.17499… in binary).
const milli = (mm: string | number) => (Number(mm) + 1e-9).toFixed(2);

/** RAW-03: `1.500 in (38.10 mm)`. */
export const fmtLen = (mm: string) => `${inch(mm)} in (${milli(mm)} mm)`;
/** Short: in the unit sizes are being typed in (RAW-03). */
export const fmtLenShort = (mm: string) => (lenUnit() === 'mm' ? `${milli(mm)} mm` : `${inch(mm)} in`);

/** `1.000 × 2.000 × 4.000 in (25.40 × 50.80 × 101.60 mm)`, with optional labels after each. */
export function fmtDims(dims: (string | number)[], marks: string[] = []): string {
  const join = (f: (v: string | number) => string) => dims.map((d, i) => `${f(d)}${marks[i] ?? ''}`).join(' × ');
  return `${join(inch)} in (${join(milli)} mm)`;
}

/** The outline's bounding box (length, width) in mm, and whether it's a plain rectangle. */
export function outlineBox(outline: Rect[]): { l: number; w: number; rect: boolean; x: number; y: number } {
  if (!outline.length) return { l: 0, w: 0, rect: true, x: 0, y: 0 };
  // After a cut the outline keeps the original piece's coordinates: measure from its own corner.
  const x = Math.min(...outline.map((r) => Number(r.x)));
  const y = Math.min(...outline.map((r) => Number(r.y)));
  const l = Math.max(...outline.map((r) => Number(r.x) + Number(r.w))) - x;
  const w = Math.max(...outline.map((r) => Number(r.y) + Number(r.h))) - y;
  const area = outline.reduce((a, r) => a + Number(r.w) * Number(r.h), 0);
  return { l, w, x, y, rect: Math.abs(area - l * w) < 1e-6 * Math.max(1, l * w) };
}

/** A piece's size in words, inches first (RAW-03). */
export function sizeText(s: Size): string {
  switch (s.shape) {
    case 'block':
      return fmtDims([s.l, s.w, s.h]);
    case 'round':
      return `Ø\u00a0${fmtDims([s.d, s.l])}`.replace(' in (', ' in (Ø\u00a0');
    case 'tube':
      return fmtDims([s.od, s.wall, s.l], [' OD', ' wall', '']);
    case 'plate':
    case 'sheet': {
      const b = outlineBox(s.outline);
      const dims = s.shape === 'plate' ? [b.l, b.w, Number(s.t)] : [b.l, b.w];
      return `${b.rect ? '' : 'L-shaped, '}${fmtDims(dims)}`;
    }
  }
}

/** A blank's size in words. */
export function blankText(b: Blank): string {
  switch (b.shape) {
    case 'block':
      return fmtDims([b.l, b.w, b.h]);
    case 'plate':
      return fmtDims([b.l, b.w, b.t]);
    case 'sheet':
      return fmtDims([b.l, b.w]);
    case 'round':
      return `Ø\u00a0${fmtDims([b.d, b.l])}`.replace(' in (', ' in (Ø\u00a0');
    case 'tube':
      return fmtDims([b.od, b.wall, b.l], [' OD', ' wall', '']);
  }
}

/** Short, for labels and narrow lists: inches only. `1 × 2 × 4 in`. */
export function sizeShort(s: Size): string {
  const i = (mm: string | number) => dec(Number(mm) / 25.4, 3);
  switch (s.shape) {
    case 'block':
      return `${i(s.l)} × ${i(s.w)} × ${i(s.h)} in`;
    case 'round':
      return `Ø${i(s.d)} × ${i(s.l)} in`;
    case 'tube':
      return `${i(s.od)} OD × ${i(s.wall)} wall × ${i(s.l)} in`;
    case 'plate':
    case 'sheet': {
      const b = outlineBox(s.outline);
      return `${b.rect ? '' : 'L '}${i(b.l)} × ${i(b.w)}${s.shape === 'plate' ? ` × ${i(s.t)}` : ''} in`;
    }
  }
}

/** A size from its dimensions in mm (keys as in `SHAPES`); null when one is missing. */
export function sizeFrom(shape: Shape, d: Record<string, string | null | undefined>): Size | null {
  const need = shapeInfo(shape).dims.map((x) => d[x.key]);
  if (need.some((v) => !v)) return null;
  const rect = (l: string, w: string): Rect[] => [{ x: '0', y: '0', w: l, h: w }];
  switch (shape) {
    case 'block':
      return { shape, l: d.l!, w: d.w!, h: d.h! };
    case 'plate':
      return { shape, t: d.t!, outline: rect(d.l!, d.w!) };
    case 'sheet':
      return { shape, outline: rect(d.l!, d.w!) };
    case 'round':
      return { shape, l: d.l!, d: d.d! };
    case 'tube':
      return { shape, l: d.l!, od: d.od!, wall: d.wall! };
  }
}

/** A blank from its dimensions in mm; null when one is missing. */
export function blankFrom(shape: Shape, d: Record<string, string | null | undefined>): Blank | null {
  const need = shapeInfo(shape).dims.map((x) => d[x.key]);
  if (need.some((v) => !v)) return null;
  const out: Record<string, string> = { shape };
  for (const x of shapeInfo(shape).dims) out[x.key] = d[x.key]!;
  return out as unknown as Blank;
}

/** The same blank, however its numbers were written (`100` and `100.0`). */
export function sameBlank(a: Blank | null | undefined, b: Blank | null | undefined): boolean {
  if (!a || !b) return !a && !b;
  if (a.shape !== b.shape) return false;
  const x = a as unknown as Record<string, string>;
  const y = b as unknown as Record<string, string>;
  return shapeInfo(a.shape).dims.every((d) => Math.abs(Number(x[d.key]) - Number(y[d.key])) < 1e-9);
}

/** A blank's (or a rectangular piece's) dimensions in mm, by key, to prefill a form. */
export function dimsOf(v: Size | Blank): Record<string, string> {
  if ('outline' in v) {
    const b = outlineBox(v.outline);
    return { l: dec(b.l, 6), w: dec(b.w, 6), ...(v.shape === 'plate' ? { t: v.t } : {}) };
  }
  const { shape: _, ...rest } = v as Record<string, string>;
  return rest;
}

/** A piece's code: its serial, or lot and piece (`LT3-1`). */
export function pieceCode(it: { serial: string | null; lot: string | null; piece?: number | null }): string | null {
  return it.serial ?? (it.lot ? (it.piece ? `${it.lot}-${it.piece}` : it.lot) : null);
}

/** LBL-02: a size for a label: inches at fixed decimals and no spaces, so every size of a shape
 * prints the same width. Sides that get cut to two decimals, as raw stock is measured; a
 * thickness, OD or wall, which must match a blank within 0.001 in (RAW-01), to three
 * (`1.00×2.00×4.00 in`, `Ø1.00×36.00 in`, `Ø1.000×0.065w×12.00 in` for a tube: OD, wall, length). */
export function sizeFixed(s: Size): string {
  const i = (mm: string | number) => (Number(mm) / 25.4).toFixed(2);
  const m = (mm: string | number) => (Number(mm) / 25.4).toFixed(3);
  switch (s.shape) {
    case 'block':
      return `${i(s.l)}×${i(s.w)}×${i(s.h)} in`;
    case 'round':
      return `Ø${i(s.d)}×${i(s.l)} in`;
    case 'tube':
      return `Ø${m(s.od)}×${m(s.wall)}w×${i(s.l)} in`;
    case 'plate':
    case 'sheet': {
      const b = outlineBox(s.outline);
      return `${b.rect ? '' : 'L '}${i(b.l)}×${i(b.w)}${s.shape === 'plate' ? `×${m(s.t)}` : ''} in`;
    }
  }
}

/** LBL-02: what an item label says under its IPN and code: where it's filed (`27CAS`), its own
 * name (STK-17) and, for a raw piece, its size (RAW-07), each laid out by the label. */
export function labelFields(
  it: { size?: Size | null; name?: string | null },
  filedCode?: string | null,
): { category: string | null; piece: string | null; dims: string | null } {
  return { category: filedCode?.trim() || null, piece: it.name?.trim() || null, dims: it.size ? sizeFixed(it.size) : null };
}

/** RAW-07: and, on labels with room, where it came from and when. */
export function labelDetail(it: { supplier: string | null; created_ms: number; size?: Size | null }): string | null {
  if (!it.size) return null;
  const day = it.created_ms ? new Date(it.created_ms).toISOString().slice(0, 10) : '';
  return [it.supplier?.trim() ?? '', day].filter(Boolean).join(' · ') || null;
}
