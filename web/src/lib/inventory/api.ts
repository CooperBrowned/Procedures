import type { MakeSpec } from '../editor/content';
// Inventory API (§20–§29): everything lives under /api/workspaces/{id}/inv/ and is answered by
// that workspace's Durable Object. Inventory is online-only (OFF-03 amended): what's saved on the
// device is only for showing a page at once while the server answers (NFR-06), never offline.

import { ApiError, batchedGet } from '../api';
import { cachedGet, forgetPending } from '../offline/cache';
import { pieceCode, type Blank, type CutAt, type Shape, type Size } from './raw';

/** PART-02: designed (revisions), catalog (bought as-is) or raw material (§30). */
export type Kind = 'designed' | 'catalogue' | 'raw';
export type Form = 'count' | 'length' | 'area' | 'liquid' | 'filament';
export type Tracking = 'serial' | 'lot' | 'none';
export type Source = 'make' | 'buy';

export interface Scheme {
  designed_letter: string;
  catalogue_letter: string;
  raw_letter: string;
  /** Recipes and mixtures: designed parts that are never stocked. */
  mix_letter: string;
  number_width: number;
  /** PROC-04: procedures are numbered from the same counter (`P00001A`). */
  procedure_letter?: string;
}

export interface Settings {
  scheme: Scheme;
  year: number;
  next_number: number;
  max_number: number;
  parts: number;
  /** RAW-01: 1 once a raw part exists (its letter is fixed from then). */
  raw_parts?: number;
  mix_parts?: number;
  /** PROC-04: how many numbers went to procedures (the procedure letter is fixed from the first). */
  procedures?: number;
  years: { year: number; archived: boolean }[];
}

export interface ParamTemplate {
  name: string;
  unit?: string | null;
  /** PART-06: a part can't be created here without it. */
  required?: boolean;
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
  /** IPN-01: as written beside a part number, year first: `27CAS`. */
  code: string | null;
  leaf: boolean;
}

export interface TreeResponse {
  tree: YearTree;
  archived: boolean;
  current: boolean;
  used: Record<string, number>;
  /** RAW-12: how many (non-void) materials there are; they have no category of their own. */
  materials: number;
  info: Record<string, CategoryInfo>;
  scheme: Scheme;
  /** IPN-01: the next part's number, the same whatever its category (`S00012A`, `M00006`). */
  next_designed: string | null;
  next_catalogue: string | null;
  next_raw: string | null;
  next_mix: string | null;
}

export interface Factors {
  unit_mass?: string | null;
  linear_density?: string | null;
  areal_density?: string | null;
  density?: string | null;
  /** RAW-17: grams in a spool of filament (1000 when unset). */
  spool_mass?: string | null;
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
  /** TRC-07 */
  imported_from?: { workspace_id: string; workspace_name: string; part_id: string; ipn: string } | null;
  /** Numbers from the system the part was imported from; shown read-only. */
  former_ipns?: { ipn: string; revision_id?: string | null }[];
  /** IPN-01: where it's filed; none for a material (its pieces are filed). */
  category?: { year: number; category_id: string } | null;
  /** RAW-13, material only: where its new pieces are filed unless someone picks another. */
  piece_category?: { year: number; category_id: string } | null;
  filings: Filing[];
  revisions: Revision[];
  description: string;
  form: Form;
  factors: Factors;
  parameters: Parameter[];
  photos: string[];
  /** §30 raw material: every piece's shape, and the kerf a cut takes (mm; ⅛ in when unset). */
  shape?: Shape | null;
  kerf?: string | null;
  /** RAW-18: the empty weight (g) of one of its containers (a liquid's, a flight-critical spool's). */
  tare?: string | null;
}

/** MAKE-02: one part line in the derived view. */
export interface MakePartLine {
  part_id: string;
  revision_id: string | null;
  name: string | null;
  ipn: string;
  letter: string | null;
  unit: string | null;
  tracking: Tracking | null;
  qty: string;
  /** RUN-01a: the letter of the revision locked after this one, and whether the part is obsolete. */
  superseded_by?: string | null;
  obsolete?: boolean;
}

export interface MakeInput extends MakePartLine {
  key: string;
  mode: 'consume' | 'install' | 'uninstall';
  via_mix: string | null;
  have: string;
  short: string;
  /** RAW-09: counted in blanks of this size. */
  blank?: Blank | null;
  shape?: Shape | null;
  /** RAW-10: of `have`, the blanks from pieces already this size (no cuts). */
  have_preferred?: string | null;
  /** BOM-10: a serial part from a BOM: how the BOM says it goes in (`mode` may be the procedure's own choice). */
  bom_mode?: 'consume' | 'install' | null;
  /** BOM-11: what the outputs are split out of. */
  split?: boolean;
}

export interface MakeDerived {
  outputs: MakePartLine[];
  inputs: MakeInput[];
  problems: string[];
  notes: string[];
  /** MAKE-14: lines of a superseded revision, with the latest locked one. */
  stale?: { list: 'makes' | 'uses' | 'installs' | 'removes'; part_id: string; name: string; from: string; to: string; to_revision_id: string; to_ipn: string }[];
}

export interface ProcRef {
  procedure_id: string;
  revision_id: string;
  letter: string;
  title: string;
  part_rev_id: string | null;
  role: 'output' | 'material' | 'install' | 'uninstall' | 'input';
}

export interface PartSummary {
  id: string;
  number: number;
  kind: Kind;
  name: string;
  ipn: string;
  category_id: string;
  year: number;
  /** IPN-01: its category as written beside the number (`27CAS`). */
  category_code: string | null;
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
  shape?: Shape | null;
  /** RAW-17: filament's grams per spool. */
  spool_g?: string | null;
}

/** BOM-09: one row of a build timeline: something made, bought or already in stock. */
export interface BuildRow {
  key: string;
  parent: string | null;
  depth: number;
  kind: 'make' | 'buy' | 'stock';
  part_id: string;
  revision_id: string | null;
  name: string;
  ipn: string;
  need: string;
  in_stock: string;
  qty: string;
  runs: number;
  maker: { procedure_id: string; revision_id: string; letter: string; title: string; code: string | null; per_run: string; build_hours: string | null } | null;
  hours: string | null;
  days: number;
  start: string;
  end: string;
  flags: ('no_procedure' | 'no_time' | 'no_lead_time' | 'truncated')[];
  critical: boolean;
  /** MAKE-01: no procedure makes this revision; these make another one (`makes_letter`). */
  other_makers?: { procedure_id: string; letter: string; title: string; code: string | null; makes_letter: string | null; wanted_letter: string | null }[];
}

export interface BuildPlan {
  today: string;
  done: string;
  days: number;
  /** Hands-on hours of everything made. */
  hours: string;
  rows: BuildRow[];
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
  shape?: Shape | null;
  /** RAW-18: a liquid's or flight-critical filament's container empty weight (g). */
  tare?: string | null;
}

export interface BomLine {
  id: string;
  child_part_id: string;
  child_revision_id: string | null;
  qty: string;
  ref_des: string;
  notes: string;
  substitutes: string[];
  /** RAW-09: a raw-material line's blank; `qty` is then a number of blanks. */
  blank?: Blank | null;
  /** BOM-10: a serial child used up making this part instead of fitted into it. */
  used_up?: boolean;
  /** BOM-11: split out of the child with other parts. */
  split?: Split | null;
}

/** BOM-11: one of the child gives `per` of this part, carrying `share` percent of its cost and mass between them. */
export interface Split {
  per: string;
  share: string;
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
    shape?: Shape | null;
  } | null;
  flags: LineFlag[];
  unit_cost: string | null;
  unit_mass: string | null;
  ext_cost: string | null;
  ext_mass: string | null;
  substitutes: PartRef[];
  tracking?: Tracking | null;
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
  blank?: Blank | null;
  used_up?: boolean;
  split?: Split | null;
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

// ---- Stock (§24) ------------------------------------------------------------------------------

export type Status = 'ok' | 'damaged' | 'scrapped' | 'consumed' | 'installed';

export interface Location {
  id: string;
  parent_id: string | null;
  name: string;
  inactive: boolean;
  notes: string;
}

export interface StockItem {
  id: string;
  part_id: string;
  revision_id: string | null;
  tracking: Tracking;
  qty: string;
  location_id: string | null;
  status: Status;
  serial: string | null;
  lot: string | null;
  installed_in: string | null;
  unit_price: string | null;
  expiry: string | null;
  supplier_lot: string | null;
  made_by_run: string | null;
  batch_id: string | null;
  mass: string | null;
  supplier: string | null;
  notes: string;
  photos: string[];
  created_ms: number;
  /** RAW-02/06: raw material's piece size, and an offcut's number in its lot. */
  size?: Size | null;
  piece?: number | null;
  /** RAW-12: where a raw piece is filed, and whether it's kept for parts filed there. */
  filed?: PieceFiling | null;
  /** STK-17: a name of its own ("Fin stock"). */
  name?: string | null;
  /** RAW-18: a container's empty weight (g). */
  tare?: string | null;
}

export interface PieceFiling {
  year: number;
  category_id: string;
  reserved: boolean;
}

/** An item with what lists show next to it. */
export interface ItemView {
  item: StockItem;
  part: PartSummary | null;
  ipn: string;
  letter: string | null;
  unit: string | null;
  location: string[] | null;
  available: boolean;
  contents?: ItemView[];
  /** Serial, or lot and piece (`LT3-1`). */
  code?: string | null;
  /** RAW-04: one piece's mass (g), when the part has a density. */
  piece_mass?: string | null;
  /** STK-08: no price paid: its estimated price per canonical unit (per piece). */
  est_price?: string | null;
  /** RAW-08: with `fits`, how many blanks the piece gives (exact unless plate or sheet). */
  yield?: number;
  yield_exact?: boolean;
  /** RAW-12: the names of the category a piece is filed under, top first. */
  filed_names?: string[] | null;
  /** IPN-01: the filing as written in a piece's code: year and category codes, `27CAS`. */
  filed_code?: string | null;
}

/** IPN-01: an item's full identifier: number, where it's filed, lot (`M00005 · 27CAS · LT3-1`, `S00012A · 27LAV · SN4`). */
export function fullCode(v: ItemView): string {
  return [v.ipn, v.filed_code, pieceCode(v.item)].filter(Boolean).join(' · ');
}

/** IPN-01: a part's number with its category beside it, `S00012A · 27CAS`. */
export function partCode(p: { ipn: string; category_code?: string | null }, ipn?: string): string {
  return [ipn ?? p.ipn, p.category_code].filter(Boolean).join(' · ');
}

export interface HistView {
  row: {
    seq: number;
    item_id: string;
    part_id: string;
    loc_before: string | null;
    loc_after: string | null;
    ops: string;
    before_q: string | null;
    after_q: string | null;
    status: Status;
    actor: string;
    ms: number;
    run_id: string | null;
    note: string | null;
    /** RAW-05: a raw piece's size before and after a cut (JSON). */
    size_b?: string | null;
    size_a?: string | null;
  };
  part: string;
  serial: string | null;
  from: string | null;
  to: string | null;
}

export interface ItemDetail extends ItemView {
  contents: ItemView[];
  installed_chain: ItemView[];
  /** BOM-10: the run that fitted it where it is, when one did. */
  fitted_by_run?: string | null;
  history: HistView[];
  runout: Runout;
}

export type Projection = { kind: 'not_enough_history' | 'not_decreasing' | 'below' } | { kind: 'days'; days: number; date_ms: number };
/** STK-16: when a part revision runs out, and the uses and stocktakes it rests on. */
export type Runout = Projection & { uses: number; counts: number; since_ms: number | null };

/** TRC-01 / BOM-06: a part whose BOM uses this one, and what this part's stock alone would make
 *  of its latest such revision (`per`: how much one takes, in this part's unit). */
export interface UsedIn {
  part: PartSummary;
  revisions: string[];
  per: string | null;
  enough_for: string | null;
  /** The using part's unit; a mix's BOM is per one of it. */
  unit: string;
  is_mix: boolean;
  /** RAW-09: the blank sizes it cuts from this raw material; `per` is then blanks. */
  blanks?: Blank[];
  /** BOM-11: it's split out of this part. */
  split?: Split | null;
}

/** STK-16: one row of the stock list: a part revision, with its total. */
export interface StockGroup {
  part: PartSummary | null;
  revision_id: string | null;
  letter: string | null;
  ipn: string;
  unit: string | null;
  tracking: Tracking;
  total: string;
  items: number;
  /** The one item, when there's only one. */
  item_id: string | null;
  codes: string[];
  more_codes: number;
  location: string[] | null;
  places: number;
  installed: number;
  damaged: number;
  expiry: string | null;
  runout: Runout;
}

export interface PartStock {
  available: string;
  value: string | null;
  /** STK-08: some of it has no price paid and is valued at its estimated price. */
  value_estimated?: boolean;
  min_qty: string | null;
  projection: Projection | null;
  runout: Runout;
  items: ItemView[];
  next: string | null;
  unit: string;
}

export interface LowStockRow {
  part: PartSummary;
  available: string;
  min_qty: string;
  projection: Projection;
}

export interface BuildCheckView {
  qty: string;
  max_buildable: string;
  /** RAW-12: how many could be built using pieces reserved for other categories, when more. */
  max_with_reserved?: string | null;
  lines: {
    need: { part_id: string; revision_id: string | null; blank?: Blank | null; per_unit: string; need: string; have: string; short: string; have_preferred?: string | null; split_per?: string | null };
    name: string | null;
    ipn: string;
    unit: string | null;
    shape?: Shape | null;
    /** RAW-12: blanks the pieces reserved for other categories would give, in all and per category (names, top first), most first. */
    reserved_elsewhere?: string | null;
    reserved_for?: { path: string[]; qty: string }[] | null;
  }[];
}

export interface AddStock {
  part_id: string;
  revision_id?: string | null;
  qty?: string;
  unit?: string;
  listing_id?: string;
  packs?: string;
  total_paid?: string;
  supplier?: string;
  supplier_lot?: string;
  expiry?: string;
  location_id: string;
  notes?: string;
  photos?: string[];
  size?: Size;
  filed?: PieceFiling;
  name?: string;
  /** RAW-15/17: containers, each holding `qty` (or each pack one), each its own lot. */
  containers?: string;
  /** RAW-18: each container's empty weight, in `tare_unit` (g when blank). */
  tare?: string;
  tare_unit?: string;
}

export type StockOpName = 'move' | 'adjust' | 'split' | 'status' | 'use-up' | 'install' | 'uninstall' | 'cut' | 'used-up-in-run' | 'revision';

export interface StockOpBody {
  qty?: string;
  unit?: string;
  to_location_id?: string;
  parent_id?: string;
  status?: Status;
  reason?: string;
  blank?: Blank;
  at?: CutAt | null;
  scrap_rest?: boolean;
  keep?: boolean;
  /** RAW-18: a count as the container's weight on the scale, in `gross_unit` (g when blank). */
  gross?: string;
  gross_unit?: string;
  /** STK-18: the locked revision it's relabeled as. */
  revision_id?: string;
}

/** STK-04: the two "used" states worded so they can't be confused. */
export const STATUS_LABEL: Record<Status, string> = {
  ok: 'OK',
  damaged: 'Damaged',
  scrapped: 'Scrapped',
  consumed: 'Used up',
  installed: 'Installed (removable)',
};

export const OP_LABEL: Record<string, string> = {
  add: 'Added',
  add_to: 'Added',
  move: 'Moved',
  transfer: 'Transferred',
  adjust: 'Count corrected',
  split: 'Split',
  set_status: 'Status changed',
  use_up: 'Used up',
  install: 'Installed',
  uninstall: 'Removed',
  cut: 'Cut',
  set_revision: 'Revision changed',
  filed: 'Filed under',
};

/** Location tree helpers. */
export function locationChildren(all: Location[], parent: string | null): Location[] {
  return all.filter((l) => l.parent_id === parent).sort((a, b) => a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' }));
}

export function locationPath(all: Location[], id: string): string[] {
  const by = new Map(all.map((l) => [l.id, l]));
  const out: string[] = [];
  let cur = by.get(id);
  while (cur && out.length < 20) {
    out.unshift(cur.name);
    cur = cur.parent_id ? by.get(cur.parent_id) : undefined;
  }
  return out;
}

/** Every location as "Storage › Shop › Shelf A", tree order, for pickers. */
export function locationOptions(all: Location[], includeInactive = false): { id: string; label: string; depth: number }[] {
  const out: { id: string; label: string; depth: number }[] = [];
  const walk = (parent: string | null, depth: number) => {
    for (const l of locationChildren(all, parent)) {
      if (l.inactive && !includeInactive) continue;
      out.push({ id: l.id, label: locationPath(all, l.id).join(' › '), depth });
      if (depth < 17) walk(l.id, depth + 1);
    }
  };
  walk(null, 0);
  return out;
}

export function itemName(v: ItemView): string {
  const id = pieceCode(v.item);
  return `${v.part?.name ?? 'Part'}${id ? ` ${id}` : ''}${v.item.name ? ` · ${v.item.name}` : ''}`;
}

export function projectionText(p: Projection | null): string {
  if (!p) return '';
  switch (p.kind) {
    case 'not_enough_history':
      return 'Not enough history to project (fewer than 3 uses or stocktakes in 90 days)';
    case 'not_decreasing':
      return 'Not being used up';
    case 'below':
      return 'At or below the minimum';
    case 'days':
      return `Reaches the minimum around ${day(p.date_ms)} (${Math.max(0, Math.round(p.days))} days)`;
  }
}

const day = (ms: number) => new Date(ms).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });

/** STK-16: when it runs out, in words, with what that rests on. */
export function runoutText(r: Runout | null | undefined): string {
  if (!r) return '';
  const n = (k: number, one: string) => `${k} ${one}${k === 1 ? '' : 's'}`;
  const basis = [r.uses ? n(r.uses, 'use') : '', r.counts ? n(r.counts, 'stocktake') : ''].filter(Boolean).join(' and ');
  switch (r.kind) {
    case 'not_enough_history':
      return 'Not enough history to project yet: it needs 3 uses or stocktakes in 90 days';
    case 'not_decreasing':
      return `Not being used up (${basis} in the last 90 days)`;
    case 'below':
      return 'None available now';
    case 'days': {
      const since = r.since_ms ? Math.max(1, Math.round((Date.now() - r.since_ms) / 86_400_000)) : 90;
      return `Runs out around ${day(r.date_ms)} (in ${Math.max(0, Math.round(r.days))} days), from ${basis} over ${n(since, 'day')}`;
    }
  }
}

/** STK-16: the short form for a list row, only when there's a date. */
export function runoutShort(r: Runout | null | undefined): string {
  return r?.kind === 'days' ? `runs out ~${new Date(r.date_ms).toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: new Date(r.date_ms).getFullYear() === new Date().getFullYear() ? undefined : 'numeric' })}` : '';
}

/** Inventory is online-only (STK-15): a GET's answer is saved only to show the page at once next
 * time (NFR-06), never to stand in offline. */
async function call<T>(path: string, init: RequestInit = {}): Promise<T> {
  const method = (init.method ?? 'GET').toUpperCase();
  if (method === 'GET' && Object.keys(init).length === 0) return cachedGet(path, () => batchedGet<T>(path), { quick: true });
  if (method !== 'GET') forgetPending();
  try {
    return await fetchJson<T>(path, init);
  } finally {
    if (method !== 'GET') forgetPending();
  }
}

async function fetchJson<T>(path: string, init: RequestInit): Promise<T> {
  const headers = new Headers(init.headers);
  if (init.body !== undefined) headers.set('Content-Type', 'application/json');
  const res = await fetch(path, { ...init, headers, credentials: 'same-origin' });
  const body = res.headers.get('Content-Type')?.includes('application/json') ? await res.json() : null;
  if (!res.ok) throw new ApiError(res.status, body?.error ?? res.statusText);
  return body as T;
}

const enc = encodeURIComponent;

/** A request whose refusal carries details (import errors): never throws on an HTTP status. */
async function send<T>(path: string, body: unknown): Promise<{ ok: boolean; status: number; body: T & { error?: string } }> {
  forgetPending();
  const res = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), credentials: 'same-origin' });
  const json = res.headers.get('Content-Type')?.includes('application/json') ? await res.json() : { error: res.statusText };
  forgetPending();
  return { ok: res.ok, status: res.status, body: json };
}

// ---- §28 traceability and exchange ----------------------------------------------------------

/** MAKE-09: a batch of a recipe (a "mix" in the data). */
export interface BatchRecord {
  id: string;
  number: string;
  part_id: string;
  part_name?: string | null;
  run_id: string;
  mixed: string;
  waste: string;
  used: string;
}

/** TRC-02: an item, what's installed in it, and what its run used up. */
export interface GenNode extends ItemView {
  run_id?: string | null;
  consumed?: { qty: string; node: GenNode }[];
  batches?: BatchRecord[];
  installed?: GenNode[];
}

/** TRC-03: an item, the runs it went into, what they made, and what it's installed in. */
export interface TraceNode extends ItemView {
  used_in?: { run_id: string; qty: string; batches: BatchRecord[]; made: TraceNode[] }[];
  installed_in?: TraceNode | null;
}

export interface ImportPlanRow {
  row: number;
  part: { id?: string; ipn?: string; name: string; existing: boolean; category_id?: string | null };
  qty: string | null;
  unit: string;
  location: string | null;
}

export interface ImportResult {
  ok: boolean;
  errors?: { row: number; error: string }[];
  rows: ImportPlanRow[];
  created?: number;
  stocked?: number;
}

/** TRC-07: the JSON inside a part bundle (procedures-core `inv::bundle`). */
export interface Bundle {
  format: string;
  version: number;
  source: { workspace_id: string; workspace_name: string; exported_ms: number };
  root: string;
  parts: { id: string; ipn: string; kind: Kind; name: string; mpn: string; photos: string[]; category: string[]; bom: { child: string }[] }[];
}

export interface BundlePlan {
  ok: boolean;
  error?: string | null;
  source: Bundle['source'];
  parts: { id: string; ipn: string; name: string; kind: Kind; category: string[]; reuse: { id: string; ipn: string; name: string } | null; suggested_category_id: string | null; category_id: string | null }[];
  created?: number;
  reused?: number;
  root?: string;
}

type PartsQuery = { q?: string; category?: string[]; kind?: Kind | 'recipe'; obsolete?: boolean; void?: boolean; params?: [string, string][]; sort?: string };

/** INV-06: the orders the lists offer. The first is each list's default (sent as no `sort`). */
export const PART_SORTS = [
  { value: 'mine', label: 'Recently edited by me' },
  { value: 'edited', label: 'Recently edited by anyone' },
  { value: 'new', label: 'Newest first' },
  { value: 'old', label: 'Oldest first' },
  { value: 'name', label: 'Name A–Z' },
  { value: 'name-desc', label: 'Name Z–A' },
  { value: 'ipn', label: 'By part number' },
] as const;
export const STOCK_SORTS = [
  { value: 'mine', label: 'Recently changed by me' },
  { value: 'edited', label: 'Recently changed by anyone' },
  { value: 'new', label: 'Newest first' },
  { value: 'old', label: 'Oldest first' },
  { value: 'part', label: 'By part name' },
  { value: 'location', label: 'By location' },
  { value: 'qty', label: 'Largest quantity first' },
  { value: 'code', label: 'By serial / lot' },
  { value: 'expiry', label: 'Expiring soonest first' },
] as const;

function partsParams(q: PartsQuery): URLSearchParams {
  const p = new URLSearchParams();
  if (q.q) p.set('q', q.q);
  if (q.category?.length) p.set('category', q.category.join(','));
  if (q.kind) p.set('kind', q.kind);
  if (q.obsolete) p.set('obsolete', '1');
  if (q.void) p.set('void', '1');
  if (q.sort) p.set('sort', q.sort);
  for (const [name, value] of q.params ?? []) p.append('param', `${name}=${value}`);
  return p;
}

/** LBL-01: where a scanned label points (members of its workspace only). */
/** LBL-01; LBL-07: a label printed during a run opens the run (`kind: 'run'`) until it has made the item. */
export const resolveCode = (code: string) => call<{ workspace_id: string; kind: 'part' | 'item' | 'location' | 'run'; id: string }>(`/api/q/${enc(code)}`);

/** LBL-05: parts and stock matching `q` in each of my workspaces. */
export const searchInventory = (q: string) =>
  call<{ workspace: { id: string; name: string }; parts: PartSummary[]; items: ItemView[] }[]>(`/api/search/inventory?q=${enc(q)}`);

/** The page a label's record lives on. */
export function recordPath(r: { workspace_id: string; kind: 'part' | 'item' | 'location' | 'run'; id: string }): string {
  if (r.kind === 'run') return `/r/${enc(r.id)}`;
  const ws = `/w/${enc(r.workspace_id)}`;
  if (r.kind === 'part') return `${ws}/parts/${enc(r.id)}`;
  if (r.kind === 'item') return `${ws}/stock/${enc(r.id)}`;
  return `${ws}/locations?at=${enc(r.id)}`;
}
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
    parts: (q: PartsQuery = {}) => {
      const s = partsParams(q).toString();
      return call<PartSummary[]>(`${base}/parts${s ? `?${s}` : ''}`);
    },
    // TRC-05: the same list as CSV, and stock on hand.
    partsCsvUrl: (q: PartsQuery = {}) => {
      const p = partsParams(q);
      p.set('format', 'csv');
      return `${base}/parts?${p}`;
    },
    stockCsvUrl: (f: { location?: string; status?: string; q?: string } = {}) => {
      const s = new URLSearchParams(Object.entries(f).filter(([, v]) => !!v) as [string, string][]).toString();
      return `${base}/stock.csv${s ? `?${s}` : ''}`;
    },
    genealogy: (id: string) => call<GenNode>(`${base}/stock/${enc(id)}/genealogy`),
    trace: (id: string) => call<{ lot: string | null; roots: TraceNode[]; truncated: boolean }>(`${base}/stock/${enc(id)}/trace`),
    importRows: (body: { rows: Record<string, string>[]; apply?: boolean; categories?: Record<string, string>; category_id?: string; location_id?: string }) =>
      send<ImportResult>(`${base}/import`, body),
    bundle: (id: string, tree: boolean) => call<Bundle>(`${part(id)}/bundle${tree ? '?tree=1' : ''}`),
    importBundle: (body: { bundle: Bundle; apply?: boolean; categories?: Record<string, string> }) => send<BundlePlan>(`${base}/bundle`, body),
    create: (p: NewPart) => call<{ part: Part; summary: PartSummary }>(`${base}/parts`, post(p)),
    /** RAW-16: raw materials of this shape (or liquids) whose name says the same material. */
    similarMaterials: (name: string, shape: string) =>
      call<{ parts: { id: string; name: string; ipn: string; obsolete: boolean; shape: string | null }[] }>(
        `${base}/parts/similar-materials?${new URLSearchParams({ name, shape })}`,
      ),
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
    /** IPN-01: file a part elsewhere; for a material, RAW-13: its pieces' default ('' for none). */
    moveCategory: (id: string, category_id: string) => call<{ part: Part; summary: PartSummary }>(`${part(id)}/category`, post({ category_id })),
    copy: (id: string, opts: { name?: string; category_id?: string } = {}) => call<{ part: Part; summary: PartSummary }>(`${part(id)}/copy`, post(opts)),
    bom: (id: string, rev: string) => call<BomView>(`${part(id)}/revisions/${enc(rev)}/bom`),
    setBom: (id: string, rev: string, lines: LineIn[]) =>
      call<{ part: Part; summary: PartSummary }>(`${part(id)}/revisions/${enc(rev)}/bom`, { method: 'PUT', body: JSON.stringify({ lines }) }),
    bump: (id: string, rev: string, line_id?: string) => call<{ part: Part; summary: PartSummary }>(`${part(id)}/revisions/${enc(rev)}/bom/bump`, post(line_id ? { line_id } : {})),
    bomCsvUrl: (id: string, rev: string, mode: 'indented' | 'flat') => `${part(id)}/revisions/${enc(rev)}/bom.csv?mode=${mode}`,
    kicadPreview: (id: string, rev: string, csv: string) => call<KicadPreview>(`${part(id)}/revisions/${enc(rev)}/bom/kicad`, post({ csv })),
    kicadApply: (id: string, rev: string, csv: string, category_id: string | null) =>
      call<{ part: Part; summary: PartSummary; created: number }>(`${part(id)}/revisions/${enc(rev)}/bom/kicad`, post({ csv, apply: true, ...(category_id ? { category_id } : {}) })),
    /** MAKE-02/03/06: what a procedure's make spec uses, with stock on hand and any problems. */
    deriveMake: (spec: MakeSpec, verification_inputs: string[] = []) => call<MakeDerived>(`${base}/make/derive`, post({ spec, verification_inputs })),
    /** MAKE-03 prompt: locked procedures that make or use this part. */
    procedures: (id: string) => call<ProcRef[]>(`${part(id)}/procedures`),
    /** LBL-01: the QR short code for each record, made on first use. */
    qrCodes: (records: { kind: 'part' | 'item' | 'location' | 'made'; id: string }[]) =>
      call<{ kind: string; id: string; code: string }[]>(`/api/workspaces/${enc(ws)}/qr`, post({ records })),
    whereUsed: (id: string) => call<UsedIn[]>(`${part(id)}/where-used`),
    locations: () => call<{ root: string; locations: { location: Location; items: number }[] }>(`${base}/locations`),
    addLocation: (name: string, parent_id: string | null) => call<{ location: Location }>(`${base}/locations`, post({ name, parent_id })),
    updateLocation: (id: string, change: Partial<Pick<Location, 'name' | 'parent_id' | 'inactive' | 'notes'>>) =>
      call<{ location: Location }>(`${base}/locations/${enc(id)}`, { method: 'PATCH', body: JSON.stringify(change) }),
    location: (id: string, deep = false, sort = '') => {
      const p = new URLSearchParams();
      if (deep) p.set('deep', '1');
      if (sort) p.set('sort', sort);
      const s = p.toString();
      return call<{ location: Location; path: string[]; children: Location[]; items: ItemView[] }>(`${base}/locations/${enc(id)}${s ? `?${s}` : ''}`);
    },
    locationHistory: (id: string, op?: string) => call<HistView[]>(`${base}/locations/${enc(id)}/history${op ? `?op=${enc(op)}` : ''}`),
    stock: (q: { part?: string; location?: string; status?: string; q?: string; sort?: string } = {}) => {
      const p = new URLSearchParams(Object.entries(q).filter(([, v]) => v) as [string, string][]);
      const s = p.toString();
      return call<ItemView[]>(`${base}/stock${s ? `?${s}` : ''}`);
    },
    /** STK-16: the stock list, one row per part revision. */
    stockGroups: (q: { location?: string; status?: string; q?: string; sort?: string } = {}) => {
      const p = new URLSearchParams(Object.entries(q).filter(([, v]) => v) as [string, string][]);
      p.set('group', '1');
      return call<StockGroup[]>(`${base}/stock?${p}`);
    },
    addStock: (b: AddStock) => call<{ items: StockItem[] }>(`${base}/stock`, post(b)),
    item: (id: string) => call<ItemDetail>(`${base}/stock/${enc(id)}`),
    itemHistory: (id: string, op?: string) => call<HistView[]>(`${base}/stock/${enc(id)}/history${op ? `?op=${enc(op)}` : ''}`),
    setItemField: (id: string, field: string, value: unknown) =>
      call<{ item: StockItem }>(`${base}/stock/${enc(id)}`, { method: 'PATCH', body: JSON.stringify({ field, value }) }),
    stockOp: (id: string, op: StockOpName, body: StockOpBody) => call<{ items: StockItem[] }>(`${base}/stock/${enc(id)}/${op}`, post(body)),
    moveMany: (item_ids: string[], to_location_id: string) => call<{ items: StockItem[] }>(`${base}/stock/move`, post({ item_ids, to_location_id })),
    partStock: (id: string, q: { rev?: string; location?: string; status?: string; q?: string; sort?: string; fits?: string } = {}) => {
      const s = new URLSearchParams(Object.entries(q).filter(([, v]) => v) as [string, string][]).toString();
      return call<PartStock>(`${part(id)}/stock${s ? `?${s}` : ''}`);
    },
    partStockHistory: (id: string, op?: string) => call<HistView[]>(`${part(id)}/stock-history${op ? `?op=${enc(op)}` : ''}`),
    /** UI-09: the parts and stock items I edited last, newest first. */
    recent: () => call<({ kind: 'part'; ms: number; part: PartSummary } | { kind: 'item'; ms: number; view: ItemView })[]>(`${base}/recent`),
    lowStock: () => call<{ low: LowStockRow[]; watch: LowStockRow[] }>(`${base}/low-stock`),
    buildCheck: (id: string, rev: string, qty: string) => call<BuildCheckView>(`${part(id)}/revisions/${enc(rev)}/build-check?qty=${enc(qty)}`),
    /** BOM-09: how long `qty` would take to build if started `today` (the device's date). */
    buildPlan: (id: string, rev: string, qty: string, useStock: boolean, today: string) =>
      call<BuildPlan>(`${part(id)}/revisions/${enc(rev)}/build-plan?qty=${enc(qty)}&stock=${useStock ? 1 : 0}&today=${enc(today)}`),
    verify: () => call<{ ok: boolean; entries?: number; broken_at?: number }>(`${base}/ledger/verify`),
  };
}

// ---- Presentation helpers --------------------------------------------------------------------

/** UNIT-01: the forms, with the icon (an Icon.svelte name), short label and the longer hover explanation. */
export const FORMS: { value: Form; label: string; icon: string; unit: string; help: string }[] = [
  { value: 'count', label: 'Count', icon: 'count', unit: 'ea', help: 'Counted in whole items: bolts, boards, motors. Can also be entered by weight once the unit mass is set.' },
  { value: 'length', label: 'Length', icon: 'length', unit: 'm', help: 'Bar, rod, tube, wire, filament, tape. Stored in meters; cutting 300 mm off a 1 m bar leaves the same bar at 700 mm.' },
  { value: 'area', label: 'Area', icon: 'area', unit: 'm²', help: 'Sheet, plate, fabric, film. Stored in square meters.' },
  { value: 'liquid', label: 'Liquid', icon: 'liquid', unit: 'g', help: 'Resin, solvent, oil. Stored and shown by mass (grams); can be entered by volume once the density is set.' },
  { value: 'filament', label: 'Filament', icon: 'filament', unit: 'g', help: '3D printer filament. Stored by mass (grams) and shown in spools; can be entered in spools, and by length once the grams per meter is set.' },
];

/** PART-02, RAW-15/17: the one unit form a part of each kind has (the core checks it too). Raw
 * material without a shape is a liquid, or filament when it's that. */
export function requiredForm(p: { kind: Kind; is_mix?: boolean; shape?: string | null; form?: Form | null }): Form {
  if (p.kind === 'raw') return p.shape ? 'count' : p.form === 'filament' ? 'filament' : 'liquid';
  return p.kind === 'designed' && p.is_mix ? 'liquid' : 'count';
}

export const TRACKING: { value: Tracking; label: string; help: string }[] = [
  { value: 'serial', label: 'Serial', help: 'Each unit gets its own serial number (SN1, SN2…). Best for things you make or track one by one.' },
  { value: 'lot', label: 'Lot', help: 'Stock comes in lots (LT1, LT2…), each with its own quantity. Best for batches, things that expire, or flight-critical consumables.' },
  { value: 'none', label: 'Quantity only', help: 'How much there is at each place, without separate lots or serials. Best for bulk hardware and consumables.' },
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
/** PROC-03: a category and every one under it (procedures and runs may be filed on any). */
export function under(tree: YearTree, id: string): string[] {
  return [id, ...childrenOf(tree, id).flatMap((k) => under(tree, k.id))];
}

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

/** PART-06: the required templates `params` has no value for (as the server's missing_required). */
export function missingRequired(templates: ParamTemplate[], params: Parameter[]): string[] {
  return templates
    .filter((t) => t.required && !params.some((p) => p.name.trim().toLowerCase() === t.name.trim().toLowerCase() && p.value.trim()))
    .map((t) => t.name.trim());
}

/** Small unit prices keep three significant figures ($0.092), others show cents. */
export function unitMoney(usd: string | null): string {
  if (usd === null) return '';
  const n = Number(usd);
  return `$${n >= 1 || n === 0 ? n.toFixed(2) : String(Number(n.toPrecision(3)))}`;
}

/** RAW-15/17: a material stocked in containers, each its own lot with an empty weight (RAW-18):
 * a liquid, or filament for flight-critical parts. */
export function hasContainers(p: { kind: Kind; shape?: Shape | null; form: Form; tracking: Tracking }): boolean {
  return p.kind === 'raw' && !p.shape && (p.form === 'liquid' || (p.form === 'filament' && p.tracking === 'lot'));
}

/** RAW-17: grams in one spool of this filament. */
export function spoolGrams(p: { factors?: Factors | null; spool_g?: string | null }): number {
  const g = Number(p.factors?.spool_mass ?? p.spool_g ?? 1000);
  return g > 0 ? g : 1000;
}

/** RAW-17: filament shown in spools with its mass beside it, `2.4 spools (2.4 kg)`. */
export function spoolsText(g: string | number, perSpool: number): string {
  const n = Number(g) / perSpool;
  const s = Number(n.toPrecision(n >= 10 ? 4 : 3));
  return `${s} spool${s === 1 ? '' : 's'} (${grams(String(g))})`;
}

/** A stock amount as people read it: filament in spools (RAW-17), else with its unit. */
export function amountText(qty: string, unit: string | null | undefined, part: { form?: Form; factors?: Factors | null; spool_g?: string | null } | null | undefined): string {
  if (part?.form === 'filament') return spoolsText(qty, spoolGrams(part));
  return !unit || unit === 'ea' ? qty : `${qty} ${unit}`;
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
