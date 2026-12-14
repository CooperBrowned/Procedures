import { describe, expect, it } from 'vitest';
import { Client, email } from './client';

// §30 Raw material (RAW-01..08): a third part kind with a shape, pieces with sizes, cutting
// with offcuts, and finding the pieces a size fits.

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function setup() {
  const c = await Client.login(email('umd.edu'));
  const ws = (await c.post('/api/workspaces', { name: 'Raw team' })).body.id as string;
  const categories = [
    { id: 'm', parent_id: null, code: 'M', name: 'Material' },
    { id: 'm-al', parent_id: 'm', code: 'AL', name: 'Aluminium' },
  ];
  expect((await c.put(inv(ws, 'tree'), { level_widths: [1, 2], categories })).status).toBe(200);
  const raw = async (name: string, shape: string, extra: Record<string, unknown> = {}) => {
    const r = await c.post(inv(ws, 'parts'), { kind: 'raw', name, category_id: 'm-al', form: 'count', tracking: 'none', shape, ...extra });
    expect(r.status, JSON.stringify(r.body)).toBe(201);
    return r.body.part;
  };
  const year = (await c.get(inv(ws, 'tree'))).body.tree.year as number;
  const add = (body: Record<string, unknown>) =>
    c.post(inv(ws, 'stock'), { location_id: 'root', ...(body.size && !('filed' in body) ? { filed: { year, category_id: 'm-al', reserved: false } } : {}), ...body });
  const op = (item: string, name: string, body: Record<string, unknown> = {}) => c.post(inv(ws, `stock/${item}/${name}`), body);
  const item = async (id: string) => (await c.get(inv(ws, `stock/${id}`))).body;
  return { c, ws, raw, add, op, item };
}

const block = (l: string, w: string, h: string) => ({ shape: 'block', l, w, h });
const plate = (l: string, w: string, t: string) => ({ shape: 'plate', t, outline: [{ x: '0', y: '0', w: l, h: w }] });

describe('Raw material (RAW-01..08)', () => {
  it('RAW-01/02 a raw part gets an M number (no category) and a shape, is counted in pieces and always lot-tracked', async () => {
    const { c, ws, raw, add } = await setup();
    const al = await raw('6061-T6 bar', 'block');
    expect(al).toMatchObject({ kind: 'raw', shape: 'block', tracking: 'lot', form: 'count' });
    expect(al.filings[0].ipn).toBe('M_00001');
    expect(al.revisions).toEqual([]);
    // IPN-01: it has no category of its own, only (RAW-13) the one its pieces default to.
    const yy = String((await c.get(inv(ws, 'tree'))).body.tree.year).padStart(2, '0');
    expect(al.category ?? null).toBeNull();
    expect(al.piece_category).toMatchObject({ category_id: 'm-al' });
    expect((await c.post(inv(ws, `parts/${al.id}/category`), { category_id: 'm-al' })).status).toBe(409);
    expect((await c.post(inv(ws, `parts/${al.id}/category`), { category_id: 'nope' })).status).toBe(400);
    let set = await c.post(inv(ws, `parts/${al.id}/category`), { category_id: 'm' });
    expect(set.status).toBe(200);
    expect(set.body.part.piece_category).toMatchObject({ category_id: 'm' });
    expect(set.body.summary.category_code).toBeNull();
    set = await c.post(inv(ws, `parts/${al.id}/category`), { category_id: '' });
    expect(set.body.part.piece_category ?? null).toBeNull();
    expect((await c.post(inv(ws, `parts/${al.id}/category`), { category_id: 'm-al' })).status).toBe(200);
    const hist = (await c.get(inv(ws, `parts/${al.id}/history`))).body;
    const moves = hist.filter((h: any) => h.type === 'part.piece_category_set').map((h: any) => [h.payload.from ?? null, h.payload.to ?? null]);
    expect(moves).toEqual(expect.arrayContaining([[`${yy}MAL`, `${yy}M`], [`${yy}M`, null], [null, `${yy}MAL`]]));
    // A copy needs no category, and keeps the default.
    const copy = await c.post(inv(ws, `parts/${al.id}/copy`), { name: '7075 bar' });
    expect(copy.status).toBe(201);
    expect(copy.body.summary).toMatchObject({ ipn: 'M_00002', category_code: null });
    expect(copy.body.part.piece_category).toMatchObject({ category_id: 'm-al' });
    expect((await c.post(inv(ws, `parts/${copy.body.part.id}/void`), { ipn: 'M_00002', reason: 'test copy' })).status).toBe(200);
    // No shape, or a shape on another kind: refused.
    expect((await c.post(inv(ws, 'parts'), { kind: 'raw', name: 'x', category_id: 'm-al', form: 'count', tracking: 'lot' })).status).toBe(400);
    expect((await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: 'x', category_id: 'm-al', form: 'count', tracking: 'none', shape: 'round' })).status).toBe(400);
    // Tracking and form can't change; build time isn't for it; kerf is.
    expect((await c.patch(inv(ws, `parts/${al.id}`), { field: 'tracking', value: 'none' })).status).toBe(400);
    expect((await c.patch(inv(ws, `parts/${al.id}`), { field: 'build_hours', value: '2' })).status).toBe(400);
    expect((await c.patch(inv(ws, `parts/${al.id}`), { field: 'kerf', value: '30' })).status).toBe(400);
    expect((await c.patch(inv(ws, `parts/${al.id}`), { field: 'kerf', value: '2' })).status).toBe(200);
    // The kind filter finds it.
    const listed = (await c.get(inv(ws, 'parts?kind=raw'))).body;
    expect((listed.parts ?? listed).map((p: any) => p.id)).toEqual([al.id]);

    // Pieces need a size of the part's shape, counted whole; a lot is LT1.
    expect((await add({ part_id: al.id, qty: '3' })).body.error).toMatch(/size of the pieces/);
    expect((await add({ part_id: al.id, qty: '3', size: { shape: 'round', l: '10', d: '5' } })).status).toBe(400);
    expect((await add({ part_id: al.id, qty: '1.5', size: block('101.6', '50.8', '25.4') })).status).toBe(400);
    const r = await add({ part_id: al.id, qty: '3', size: block('101.6', '50.8', '25.4'), total_paid: '30' });
    expect(r.status).toBe(201);
    expect(r.body.items[0]).toMatchObject({ lot: 'LT1', qty: '3', unit_price: '10', size: block('101.6', '50.8', '25.4') });
    // A size on a part that isn't raw: refused.
    const nut = (await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: 'Nut', category_id: 'm-al', form: 'count', tracking: 'none' })).body.part;
    expect((await add({ part_id: nut.id, qty: '3', size: block('1', '1', '1') })).status).toBe(400);
  });

  it('RAW-05/06 cutting one of several pieces makes an offcut LT1-1; the only piece is cut in place', async () => {
    const { c, ws, raw, add, op, item } = await setup();
    const rod = await raw('6061 round', 'round', { factors: { density: '2.7' } });
    const lot = (await add({ part_id: rod.id, qty: '3', size: { shape: 'round', l: '914.4', d: '25.4' }, total_paid: '108' })).body.items[0];
    // A cut needs a reason outside a run, and a blank that fits.
    expect((await op(lot.id, 'cut', { blank: { shape: 'round', l: '101.6', d: '25' } })).status).toBe(400);
    expect((await op(lot.id, 'cut', { blank: { shape: 'round', l: '101.6', d: '30' }, reason: 'Nozzle' })).body.error).toMatch(/doesn't fit/);
    let r = await op(lot.id, 'cut', { blank: { shape: 'round', l: '101.6', d: '25' }, reason: 'Nozzle' });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const off = r.body.items.find((i: any) => i.id !== lot.id);
    // 914.4 − 101.6 − 3.175 kerf = 809.625, with its share of the price.
    expect(off).toMatchObject({ lot: 'LT1', piece: 1, qty: '1', size: { shape: 'round', l: '809.625', d: '25.4' }, unit_price: '31.875' });
    expect((await item(lot.id)).item.qty).toBe('2');
    const view = await item(off.id);
    expect(view.code).toBe('LT1-1');
    expect(Number(view.piece_mass)).toBeCloseTo(1107.6, 0);
    // The next offcut from the lot is piece 2; found by searching its code.
    r = await op(lot.id, 'cut', { blank: { shape: 'round', l: '50', d: '25' }, reason: 'Nozzle' });
    expect(r.body.items.find((i: any) => i.id !== lot.id).piece).toBe(2);
    const found = (await c.get(inv(ws, 'stock?q=lt1-2'))).body;
    expect(found.map((v: any) => v.code)).toEqual(['LT1-2']);
    // The only piece: cut in place, then scrapped rest uses it up.
    r = await op(off.id, 'cut', { blank: { shape: 'round', l: '100', d: '25' }, reason: 'Fin can' });
    expect(r.body.items).toHaveLength(1);
    expect(r.body.items[0]).toMatchObject({ id: off.id, size: { l: '706.45' } });
    const offHist = (await item(off.id)).history;
    expect(JSON.parse(offHist[0].row.size_a).l).toBe('706.45');
    expect(JSON.parse(offHist[0].row.size_b).l).toBe('809.625');
    expect(offHist[0].serial).toBe('LT1-1');
    r = await op(off.id, 'cut', { blank: { shape: 'round', l: '100', d: '25' }, reason: 'Fin can', scrap_rest: true });
    expect(r.body.items[0].status).toBe('consumed');
    // Whole pieces only for every other operation; history says "cut".
    expect((await op(lot.id, 'use-up', { qty: '0.5', reason: 'x' })).status).toBe(400);
    const hist = (await c.get(inv(ws, `parts/${rod.id}/stock-history`))).body;
    expect(hist.some((h: any) => h.row.ops.includes('cut'))).toBe(true);
  });

  it('RAW-14 a cut can keep both pieces: the one cut off is a new piece of the lot, and nothing is used', async () => {
    const { c, ws, raw, add, op, item } = await setup();
    const rod = await raw('6061 round', 'round');
    const lot = (await add({ part_id: rod.id, qty: '3', size: { shape: 'round', l: '1000', d: '25.4' }, total_paid: '120' })).body.items[0];
    // No reason needed; one of several: what's left is LT1-1 and the one kept LT1-2, priced by length.
    let r = await op(lot.id, 'cut', { blank: { shape: 'round', l: '250', d: '25.4' }, keep: true });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const made = r.body.items.filter((i: any) => i.id !== lot.id).sort((a: any, b: any) => a.piece - b.piece);
    expect(made).toMatchObject([
      { piece: 1, status: 'ok', size: { l: '746.825' }, unit_price: '29.873' },
      { piece: 2, status: 'ok', size: { l: '250' }, unit_price: '10' },
    ]);
    expect((await item(lot.id)).item.qty).toBe('2');
    // The only piece: it stays what's left, and the one kept is the next piece of the lot.
    const kept = made[1];
    r = await op(kept.id, 'cut', { blank: { shape: 'round', l: '100', d: '25.4' }, keep: true });
    const after = r.body.items.find((i: any) => i.id !== kept.id);
    expect((await item(kept.id)).item.size.l).toBe('146.825');
    expect((await item(after.id)).code).toBe('LT1-3');
    // The history says cut; nothing was used, so the part's stock still holds it all.
    const hist = (await item(kept.id)).history;
    expect(hist[0].row.ops).toContain('cut');
    expect((await c.get(inv(ws, `parts/${rod.id}/stock`))).body.items).toHaveLength(4);
  });

  it('RAW-05 plate cuts at a corner leave one L-shaped piece; RAW-08 fits finds pieces with their yield', async () => {
    const { c, ws, raw, add, op } = await setup();
    const p = await raw('6061 plate', 'plate');
    const big = (await add({ part_id: p.id, qty: '1', size: plate('304.8', '304.8', '6.35') })).body.items[0];
    const small = (await add({ part_id: p.id, qty: '1', size: plate('101.6', '101.6', '6.35') })).body.items[0];
    await add({ part_id: p.id, qty: '1', size: plate('304.8', '304.8', '6') });
    // Thickness must match within 0.001 in: 6 mm plate doesn't fit a 1/4 in demand.
    const need = (l: string, w: string, t: string) => JSON.stringify({ shape: 'plate', l, w, t });
    let s = (await c.get(inv(ws, `parts/${p.id}/stock?fits=${encodeURIComponent(need('100', '100', '6.35'))}`))).body;
    expect(s.items.map((v: any) => v.item.id).sort()).toEqual([big.id, small.id].sort());
    expect(s.items.find((v: any) => v.item.id === big.id)).toMatchObject({ yield: 4, yield_exact: false }); // 2 × 2: three would need 306.35 mm with the kerf
    s = (await c.get(inv(ws, `parts/${p.id}/stock?fits=${encodeURIComponent(need('200', '200', '6.35'))}`))).body;
    expect(s.items.map((v: any) => v.item.id)).toEqual([big.id]);
    expect((await c.get(inv(ws, `parts/${p.id}/stock?fits=nope`))).status).toBe(400);

    const r = await op(big.id, 'cut', { blank: { shape: 'plate', l: '100', w: '50', t: '6.35' }, reason: 'Bulkhead' });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const rest = r.body.items[0].size;
    expect(rest.shape).toBe('plate');
    expect(rest.outline.length).toBe(2);
    const area = rest.outline.reduce((a: number, x: any) => a + Number(x.w) * Number(x.h), 0);
    expect(area).toBeCloseTo(304.8 * 304.8 - 103.175 * 53.175, 0);
    // Still fits a 200 × 200, and not a 300 × 300.
    s = (await c.get(inv(ws, `parts/${p.id}/stock?fits=${encodeURIComponent(need('200', '200', '6.35'))}`))).body;
    expect(s.items.map((v: any) => v.item.id)).toEqual([big.id]);
    s = (await c.get(inv(ws, `parts/${p.id}/stock?fits=${encodeURIComponent(need('300', '300', '6.35'))}`))).body;
    expect(s.items).toEqual([]);
    // A blank of the wrong shape: refused.
    expect((await op(big.id, 'cut', { blank: { shape: 'round', l: '10', d: '10' }, reason: 'x' })).status).toBe(400);
  });

  it('RAW-01 the raw letter can change until the first raw part exists', async () => {
    const { c, ws, raw } = await setup();
    await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: 'Nut', category_id: 'm-al', form: 'count', tracking: 'none' });
    let s = (await c.get(inv(ws, 'settings'))).body;
    expect(s.scheme.raw_letter).toBe('M');
    expect((await c.patch(inv(ws, 'settings'), { ...s.scheme, raw_letter: 'B' })).status).toBe(200);
    expect((await c.patch(inv(ws, 'settings'), { ...s.scheme, raw_letter: 'S' })).status).toBe(400);
    expect((await c.patch(inv(ws, 'settings'), { ...s.scheme, raw_letter: 'R' })).status, 'R is the recipe letter').toBe(400);
    expect((await c.patch(inv(ws, 'settings'), { ...s.scheme, designed_letter: 'Q', raw_letter: 'B' })).status).toBe(409);
    const p = await raw('Tube', 'tube');
    expect(p.filings[0].ipn).toMatch(/^B/);
    s = (await c.get(inv(ws, 'settings'))).body;
    expect(s.raw_parts).toBe(1);
    expect((await c.patch(inv(ws, 'settings'), { ...s.scheme, raw_letter: 'M' })).status).toBe(409);
  });
});
