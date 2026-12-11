// TRC-06: column mapping for CSV import, with presets for KiCad BOMs and InvenTree exports.
// The server checks the mapped rows (procedures-core `inv::import`); this only moves cells.

export const FIELDS = [
  ['name', 'Name'],
  ['ipn', 'IPN of an existing part'],
  ['former_ipn', 'Old part number (from the system you’re leaving)'],
  ['kind', 'Kind (catalogue / designed)'],
  ['category', 'Category'],
  ['description', 'Description'],
  ['manufacturer', 'Manufacturer'],
  ['mpn', 'MPN'],
  ['unit', 'Unit'],
  ['tracking', 'Tracking (none / lot / serial)'],
  ['supplier', 'Supplier'],
  ['sku', 'Supplier SKU'],
  ['url', 'Supplier link'],
  ['qty', 'Opening quantity'],
  ['location', 'Location'],
  ['unit_price', 'Unit price (USD)'],
  ['expiry', 'Expiry (YYYY-MM-DD)'],
  ['supplier_lot', 'Supplier lot'],
  ['notes', 'Notes'],
] as const;

export type Field = (typeof FIELDS)[number][0];
export type RowIn = Partial<Record<Field, string>>;
/** Field → column index, or -1 for none. */
export type Mapping = Record<Field, number>;

export interface Preset {
  id: string;
  label: string;
  hint: string;
  /** Header spellings for each field, lowercased, best first. */
  headers: Partial<Record<Field, string[]>>;
  /** Fix up a mapped row (combine columns, translate values). */
  fix?: (row: RowIn, cells: Record<string, string>) => RowIn;
}

const GENERIC: Preset['headers'] = {
  name: ['name', 'part name', 'part', 'title'],
  ipn: ['ipn', 'part number', 'internal part number'],
  former_ipn: ['old part number', 'old ipn', 'former ipn', 'legacy ipn'],
  kind: ['kind', 'type'],
  category: ['category', 'category path', 'category name'],
  description: ['description', 'desc'],
  manufacturer: ['manufacturer', 'mfr', 'manufacturer name', 'mfg'],
  mpn: ['mpn', 'manufacturer part number', 'mfr part number', 'mfr. #', 'mfr #'],
  unit: ['unit', 'units', 'uom'],
  tracking: ['tracking', 'trackable'],
  supplier: ['supplier', 'supplier name', 'vendor'],
  sku: ['sku', 'supplier part number', 'supplier sku', 'digikey part number', 'mouser part number', 'lcsc'],
  url: ['url', 'link', 'supplier link'],
  qty: ['qty', 'quantity', 'stock', 'in stock', 'on hand', 'count'],
  location: ['location', 'location path', 'bin', 'storage'],
  unit_price: ['unit price', 'price', 'purchase price', 'cost'],
  expiry: ['expiry', 'expiry date', 'expires'],
  supplier_lot: ['supplier lot', 'batch', 'batch code', 'lot'],
  notes: ['notes', 'note', 'comment'],
};

export const PRESETS: Preset[] = [
  { id: 'generic', label: 'Any spreadsheet', hint: 'Columns are matched by their headings; change any of them below.', headers: GENERIC },
  {
    id: 'kicad',
    label: 'KiCad BOM',
    hint: 'One part per Value and Footprint. Quantities in a BOM are what a board needs, not stock, so they aren’t imported.',
    headers: {
      name: ['value'],
      description: ['reference', 'references', 'designator', 'ref'],
      manufacturer: GENERIC.manufacturer,
      mpn: GENERIC.mpn,
      supplier: ['supplier', 'vendor', 'distributor'],
      sku: GENERIC.sku,
      url: ['datasheet'],
    },
    fix: (row, cells) => {
      const fp = cells['footprint']?.split(':').pop()?.trim();
      return { ...row, name: [row.name, fp].filter(Boolean).join(' '), description: row.description ? `Used at ${row.description}` : '', url: row.url?.startsWith('http') ? row.url : '' };
    },
  },
  {
    id: 'inventree-parts',
    label: 'InvenTree parts export',
    hint: 'From Parts → Export in InvenTree. Map each InvenTree category to one of yours below.',
    headers: {
      name: ['name'],
      former_ipn: ['ipn'],
      description: ['description'],
      category: ['category path', 'category name', 'category'],
      unit: ['units'],
      tracking: ['trackable'],
      kind: ['assembly'],
      notes: ['notes', 'keywords'],
      manufacturer: GENERIC.manufacturer,
      mpn: GENERIC.mpn,
      supplier: ['supplier name', 'supplier'],
      sku: ['sku', 'supplier part number'],
    },
    fix: (row) => ({ ...row, kind: /^(true|yes|1)$/i.test(row.kind ?? '') ? 'designed' : 'catalogue', unit: /^(each|pcs|piece|pieces)?$/i.test(row.unit ?? '') ? '' : row.unit }),
  },
  {
    id: 'inventree-stock',
    label: 'InvenTree stock export',
    hint: 'From Stock → Export in InvenTree, after importing its parts. Rows match parts by their InvenTree IPN, else by name.',
    headers: {
      name: ['part name', 'part'],
      ipn: [],
      former_ipn: ['part ipn', 'ipn'],
      qty: ['quantity'],
      location: ['location name', 'location path', 'location'],
      unit_price: ['purchase price', 'purchase_price'],
      supplier_lot: ['batch', 'batch code'],
      expiry: ['expiry date', 'expiry'],
      notes: ['notes'],
    },
  },
];

/** The preset's best guess at which column holds each field. */
export function guess(preset: Preset, headers: string[]): Mapping {
  const lower = headers.map((h) => h.trim().toLowerCase());
  const out = {} as Mapping;
  for (const [f] of FIELDS) {
    const names = preset.headers[f] ?? [];
    out[f] = names.map((n) => lower.indexOf(n)).find((i) => i >= 0) ?? -1;
  }
  return out;
}

/** Spreadsheet rows (without the header) → import rows. */
export function mapRows(preset: Preset, headers: string[], rows: string[][], mapping: Mapping): RowIn[] {
  return rows.map((cells) => {
    const row: RowIn = {};
    for (const [f] of FIELDS) {
      const i = mapping[f];
      if (i >= 0 && cells[i] !== undefined && cells[i].trim() !== '') row[f] = cells[i].trim();
    }
    const named: Record<string, string> = {};
    headers.forEach((h, i) => (named[h.trim().toLowerCase()] = cells[i] ?? ''));
    return preset.fix ? preset.fix(row, named) : row;
  });
}
