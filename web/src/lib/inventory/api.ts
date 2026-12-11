// Inventory API (§20–§29): everything lives under /api/workspaces/{id}/inv/ and is answered by
// that workspace's Durable Object. Inventory is online-only (OFF-03 amended), so nothing here
// reads through the offline cache.

import { ApiError } from '../api';

export type Kind = 'designed' | 'catalogue';
export type Form = 'count' | 'length' | 'area' | 'liquid';
export type Tracking = 'serial' | 'lot' | 'none';
export type Source = 'make' | 'buy';

export interface Scheme {
  designed_letter: string;
  catalogue_letter: string;
  number_width: number;
}

export interface Settings {
  scheme: Scheme;
  year: number;
  next_number: number;
  max_number: number;
  parts: number;
  years: { year: number; archived: boolean }[];
}

export interface ParamTemplate {
  name: string;
  unit?: string | null;
}

export interface Category {
  id: string;
  parent_id: string | null;
  code: string;
  name: string;
  /** PART-06: parameters parts created here (or below) are prompted for. */
  params?: ParamTemplate[];
}

export interface YearTree {
  year: number;
  level_widths: number[];
  categories: Category[];
}

export interface CategoryInfo {
  prefix: string;
  leaf: boolean;
  next_designed: string | null;
  next_catalogue: string | null;
}

export interface TreeResponse {
  tree: YearTree;
  archived: boolean;
  current: boolean;
  used: Record<string, number>;
  info: Record<string, CategoryInfo>;
  scheme: Scheme;
}

export interface Factors {
  unit_mass?: string | null;
  linear_density?: string | null;
  areal_density?: string | null;
  density?: string | null;
}

export interface Parameter {
  name: string;
  value: string;
  unit?: string | null;
}

export interface PriceBreak {
  qty: string;
  usd: string;
}

export interface SupplierListing {
  id: string;
  supplier: string;
  sku: string;
  url: string;
  pack_amount: string;
  pack_unit: string;
  price_breaks: PriceBreak[];
  currency: string;
  moq: string | null;
  lead_days: string | null;
  revision_id: string | null;
  preferred: boolean;
}

export interface Revision {
  id: string;
  letter: string;
  year: number;
  category_id: string;
  ipn: string;
  locked: boolean;
  inactive: boolean;
  superseded_by: string | null;
  description: string;
  form: Form;
  factors: Factors;
  design_mass: string | null;
  parameters: Parameter[];
  bom: unknown[];
  photos: string[];
}

export interface Filing {
  year: number;
  category_id: string;
  ipn: string;
}

export interface Part {
  id: string;
  number: number;
  kind: Kind;
  name: string;
  is_mix: boolean;
  tracking: Tracking;
  source: Source | null;
  notes: string;
  est_price: string | null;
  min_qty: string | null;
  build_hours: string | null;
  lead_days: string | null;
  manufacturer: string;
  mpn: string;
  alternates: { manufacturer: string; mpn: string }[];
  suppliers: SupplierListing[];
  obsolete: boolean;
  void: { by: string; at_ms: number; reason: string } | null;
  copied_from: string | null;
  filings: Filing[];
  revisions: Revision[];
  description: string;
  form: Form;
  factors: Factors;
  parameters: Parameter[];
  photos: string[];
}

export interface PartSummary {
  id: string;
  number: number;
  kind: Kind;
  name: string;
  ipn: string;
  category_id: string;
  year: number;
  is_mix: boolean;
  tracking: Tracking;
  form: Form;
  obsolete: boolean;
  void: boolean;
  revision: string | null;
  released: boolean;
  /** PART-11: estimated USD per canonical unit, and where it came from. */
  price: string | null;
  price_source: 'manual' | 'supplier' | null;
  updated_ms: number;
}

export interface PartDetail {
  part: Part;
  summary: PartSummary;
  ipns: string[];
  copied_from: { id: string; ipn: string; name: string } | null;
  has_stock: boolean;
}

export interface LedgerEntry {
  seq: number;
  id: string;
  actor_user_id: string;
  at_ms: number;
  type: string;
  payload: Record<string, unknown>;
  hash: string;
}

export interface NewPart {
  kind: Kind;
  name: string;
  category_id: string;
  form: Form;
  factors?: Factors;
  tracking: Tracking;
  is_mix?: boolean;
  source?: Source | null;
  description?: string;
  manufacturer?: string;
  mpn?: string;
  parameters?: Parameter[];
}

export interface BomLine {
  id: string;
  child_part_id: string;
  child_revision_id: string | null;
  qty: string;
  ref_des: string;
  notes: string;
  substitutes: string[];
}

export type LineFlag = { flag: 'superseded'; detail: string } | { flag: 'obsolete' } | { flag: 'void' } | { flag: 'unlocked' };

export interface PartRef {
  id: string;
  ipn?: string;
  name?: string;
}

export interface BomViewLine {
  line: BomLine;
  child: {
    id: string;
    name: string;
    kind: Kind;
    is_mix: boolean;
    form: Form;
    unit: string;
    ipn: string;
    letter: string;
    latest: { id: string; letter: string } | null;
    obsolete: boolean;
    void: boolean;
  } | null;
  flags: LineFlag[];
  unit_cost: string | null;
  unit_mass: string | null;
  ext_cost: string | null;
  ext_mass: string | null;
  substitutes: PartRef[];
}

export interface BomView {
  revision_id: string;
  letter: string;
  locked: boolean;
  lines: BomViewLine[];
  total: { cost: string; mass: string; missing_cost: PartRef[]; missing_mass: PartRef[] };
}

/** What the BOM editor sends: a quantity in any unit the child accepts (BOM-01). */
export interface LineIn {
  id?: string;
  child_part_id: string;
  child_revision_id?: string | null;
  qty: string;
  unit?: string;
  ref_des?: string;
  notes?: string;
  substitutes?: string[];
}

export interface KicadLine {
  refs: string[];
  qty: number;
  value: string;
  footprint: string;
  manufacturer: string;
  mpn: string;
}

export interface KicadPreview {
  lines: { line: KicadLine; match: PartSummary | null; new_name: string }[];
  to_create: number;
}

async function call<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);
  if (init.body !== undefined) headers.set('Content-Type', 'application/json');
  const res = await fetch(path, { ...init, headers, credentials: 'same-origin' });
  const body = res.headers.get('Content-Type')?.includes('application/json') ? await res.json() : null;
  if (!res.ok) throw new ApiError(res.status, body?.error ?? res.statusText);
  return body as T;
}

const enc = encodeURIComponent;
const post = (body: unknown = {}): RequestInit => ({ method: 'POST', body: JSON.stringify(body) });

export function inventory(ws: string) {
  const base = `/api/workspaces/${enc(ws)}/inv`;
  const part = (id: string) => `${base}/parts/${enc(id)}`;
  return {
    settings: () => call<Settings>(`${base}/settings`),
    setScheme: (s: Partial<Scheme>) => call<{ scheme: Scheme }>(`${base}/settings`, { method: 'PATCH', body: JSON.stringify(s) }),
    tree: (year?: number) => call<TreeResponse>(`${base}/tree${year ? `?year=${year}` : ''}`),
    saveTree: (t: { level_widths: number[]; categories: Category[] }) => call<{ tree: YearTree }>(`${base}/tree`, { method: 'PUT', body: JSON.stringify(t) }),
    newYear: (year: number) => call<{ year: number }>(`${base}/year`, post({ year })),
    parts: (q: { q?: string; category?: string[]; kind?: Kind; obsolete?: boolean; void?: boolean; params?: [string, string][] } = {}) => {
      const p = new URLSearchParams();
      if (q.q) p.set('q', q.q);
      if (q.category?.length) p.set('category', q.category.join(','));
      if (q.kind) p.set('kind', q.kind);
      if (q.obsolete) p.set('obsolete', '1');
      if (q.void) p.set('void', '1');
      for (const [name, value] of q.params ?? []) p.append('param', `${name}=${value}`);
      const s = p.toString();
      return call<PartSummary[]>(`${base}/parts${s ? `?${s}` : ''}`);
    },
    create: (p: NewPart) => call<{ part: Part; summary: PartSummary }>(`${base}/parts`, post(p)),
    byIpn: (ipn: string) => call<{ part_id: string }>(`${base}/ipn/${enc(ipn)}`),
    part: (id: string) => call<PartDetail>(part(id)),
    history: (id: string) => call<LedgerEntry[]>(`${part(id)}/history`),
    setField: (id: string, field: string, value: unknown, revision_id?: string | null) =>
      call<{ part: Part; summary: PartSummary; changed: boolean }>(part(id), { method: 'PATCH', body: JSON.stringify({ field, value, ...(revision_id ? { revision_id } : {}) }) }),
    startRevision: (id: string, category_id?: string) => call<{ part: Part; summary: PartSummary }>(`${part(id)}/revisions`, post(category_id ? { category_id } : {})),
    lock: (id: string, rev: string) => call<{ part: Part; summary: PartSummary }>(`${part(id)}/revisions/${enc(rev)}/lock`, post()),
    setDraftInactive: (id: string, rev: string, value: boolean) => call<{ part: Part }>(`${part(id)}/revisions/${enc(rev)}/inactive`, post({ value })),
    setObsolete: (id: string, value: boolean) => call<{ part: Part }>(`${part(id)}/obsolete`, post({ value })),
    void: (id: string, ipn: string, reason: string) => call<{ part: Part }>(`${part(id)}/void`, post({ ipn, reason })),
    refile: (id: string, category_id: string) => call<{ part: Part; summary: PartSummary }>(`${part(id)}/refile`, post({ category_id })),
    copy: (id: string) => call<{ part: Part; summary: PartSummary }>(`${part(id)}/copy`, post()),
    bom: (id: string, rev: string) => call<BomView>(`${part(id)}/revisions/${enc(rev)}/bom`),
    setBom: (id: string, rev: string, lines: LineIn[]) =>
      call<{ part: Part; summary: PartSummary }>(`${part(id)}/revisions/${enc(rev)}/bom`, { method: 'PUT', body: JSON.stringify({ lines }) }),
    bump: (id: string, rev: string, line_id?: string) => call<{ part: Part; summary: PartSummary }>(`${part(id)}/revisions/${enc(rev)}/bom/bump`, post(line_id ? { line_id } : {})),
    bomCsvUrl: (id: string, rev: string, mode: 'indented' | 'flat') => `${part(id)}/revisions/${enc(rev)}/bom.csv?mode=${mode}`,
    kicadPreview: (id: string, rev: string, csv: string) => call<KicadPreview>(`${part(id)}/revisions/${enc(rev)}/bom/kicad`, post({ csv })),
    kicadApply: (id: string, rev: string, csv: string, category_id: string | null) =>
      call<{ part: Part; summary: PartSummary; created: number }>(`${part(id)}/revisions/${enc(rev)}/bom/kicad`, post({ csv, apply: true, ...(category_id ? { category_id } : {}) })),
    whereUsed: (id: string) => call<{ part: PartSummary; revisions: string[] }[]>(`${part(id)}/where-used`),
    verify: () => call<{ ok: boolean; entries?: number; broken_at?: number }>(`${base}/ledger/verify`),
  };
}

// ---- Presentation helpers --------------------------------------------------------------------

/** UNIT-01: the four forms, with the icon, short label and the longer hover explanation. */
export const FORMS: { value: Form; label: string; icon: string; unit: string; help: string }[] = [
  { value: 'count', label: 'Count', icon: '#', unit: 'ea', help: 'Counted in whole items: bolts, boards, motors. Can also be entered by weight once the unit mass is set.' },
  { value: 'length', label: 'Length', icon: '↔', unit: 'm', help: 'Bar, rod, tube, wire, filament, tape. Stored in metres; cutting 300 mm off a 1 m bar leaves the same bar at 700 mm.' },
  { value: 'area', label: 'Area', icon: '▦', unit: 'm²', help: 'Sheet, plate, fabric, film. Stored in square metres.' },
  { value: 'liquid', label: 'Liquid', icon: '💧', unit: 'g', help: 'Resin, solvent, oil. Stored and shown by mass (grams); can be entered by volume once the density is set.' },
];

export const TRACKING: { value: Tracking; label: string; help: string }[] = [
  { value: 'serial', label: 'Serial', help: 'Each unit gets its own serial number (SN001, SN002…). Best for things you make or track one by one.' },
  { value: 'lot', label: 'Lot', help: 'Stock comes in lots (L0001…), each with its own quantity. Best for batches, things that expire, or flight-critical consumables.' },
  { value: 'none', label: 'None', help: 'Just quantities. Best for bulk hardware and consumables.' },
];

/** PART-05: the suggestion shown in the create form. */
export function suggestTracking(kind: Kind, isMix: boolean, expectedQty: number | null, expiresOrCritical: boolean): Tracking {
  if (isMix) return 'none';
  if (kind === 'designed') return expectedQty !== null && expectedQty >= 10 ? 'lot' : 'serial';
  return expiresOrCritical ? 'lot' : 'none';
}

export function childrenOf(tree: YearTree, parent: string | null): Category[] {
  return tree.categories.filter((c) => (c.parent_id ?? null) === parent).sort((a, b) => a.code.localeCompare(b.code));
}

export function pathOf(tree: YearTree, id: string): Category[] {
  const byId = new Map(tree.categories.map((c) => [c.id, c]));
  const out: Category[] = [];
  let cur = byId.get(id);
  while (cur && out.length < 10) {
    out.unshift(cur);
    cur = cur.parent_id ? byId.get(cur.parent_id) : undefined;
  }
  return out;
}

/** Every leaf at or under `id` (for filtering a list by a branch). */
export function leavesUnder(tree: YearTree, id: string): string[] {
  const kids = childrenOf(tree, id);
  if (!kids.length) return [id];
  return kids.flatMap((k) => leavesUnder(tree, k.id));
}

export const money = (usd: string | null) => (usd === null ? '' : `$${Number(usd).toFixed(2)}`);

/** PART-06: the templates for a category, its ancestors' first; the first of each name wins. */
export function paramTemplates(tree: YearTree, id: string): ParamTemplate[] {
  const out: ParamTemplate[] = [];
  for (const c of pathOf(tree, id)) {
    for (const t of c.params ?? []) {
      if (!out.some((o) => o.name.trim().toLowerCase() === t.name.trim().toLowerCase())) out.push(t);
    }
  }
  return out;
}

/** Small unit prices keep three significant figures ($0.092), others show cents. */
export function unitMoney(usd: string | null): string {
  if (usd === null) return '';
  const n = Number(usd);
  return `$${n >= 1 || n === 0 ? n.toFixed(2) : String(Number(n.toPrecision(3)))}`;
}

/** UNIT-05: grams shown as g or kg. */
export function grams(g: string | null): string {
  if (g === null) return '';
  const n = Number(g);
  return n >= 1000 ? `${Number((n / 1000).toPrecision(4))} kg` : `${Number(n.toPrecision(4))} g`;
}

/** "300 mm" gives { qty: '300', unit: 'mm' }; a bare number keeps the canonical unit. */
export function splitQty(text: string): { qty: string; unit: string } {
  const m = /^\s*([-+]?(?:\d+\.?\d*|\.\d+))\s*(.*?)\s*$/.exec(text);
  return m ? { qty: m[1]!, unit: m[2]! } : { qty: text.trim(), unit: '' };
}

/** Exact decimal-point shift: shiftDecimal('0.3', 3) is '300' (BOM-04 recipes shown per kg). */
export function shiftDecimal(v: string, n: number): string {
  const m = /^([+-]?)(\d*)(?:\.(\d*))?$/.exec(v.trim());
  if (!m || (!m[2] && !m[3])) return v;
  const sign = m[1]!;
  const int = m[2]!;
  let digits = int + (m[3] ?? '');
  let point = int.length + n;
  if (point < 0) {
    digits = '0'.repeat(-point) + digits;
    point = 0;
  }
  if (point > digits.length) digits += '0'.repeat(point - digits.length);
  const ip = digits.slice(0, point).replace(/^0+(?=\d)/, '') || '0';
  const fp = digits.slice(point).replace(/0+$/, '');
  return sign + ip + (fp ? `.${fp}` : '');
}
