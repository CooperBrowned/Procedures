import { describe, expect, it } from 'vitest';
import { Client, email } from './client';

// STK-16: the stock list is one row per part revision with its total; a row opens that
// revision's serials, lots or places; every part revision has a projected runout date from its
// uses and stocktakes over the last 90 days.

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function setup() {
  const c = await Client.login(email('umd.edu'));
  const ws = (await c.post('/api/workspaces', { name: 'Runout team' })).body.id as string;
  const categories = [
    { id: 'l', parent_id: null, code: 'L', name: 'Launch vehicle' },
    { id: 'l-av', parent_id: 'l', code: 'AV', name: 'Avionics' },
    { id: 'g', parent_id: null, code: 'G', name: 'Ground' },
    { id: 'g-hw', parent_id: 'g', code: 'HW', name: 'Hardware' },
  ];
  expect((await c.put(inv(ws, 'tree'), { level_widths: [1, 2], categories })).status).toBe(200);
  const part = async (body: Record<string, unknown>) => (await c.post(inv(ws, 'parts'), body)).body.part;
  const catalogue = (name: string, tracking = 'none') => part({ kind: 'catalogue', name, category_id: 'g-hw', form: 'count', tracking });
  const designed = (name: string) => part({ kind: 'designed', name, category_id: 'l-av', form: 'count', tracking: 'serial' });
  const lock = (p: any) => c.post(inv(ws, `parts/${p.id}/revisions/${p.revisions.at(-1).id}/lock`));
  const loc = async (name: string) => (await c.post(inv(ws, 'locations'), { name })).body.location;
  const add = async (body: Record<string, unknown>) => (await c.post(inv(ws, 'stock'), body)).body.items;
  const op = (item: string, name: string, body: Record<string, unknown>) => c.post(inv(ws, `stock/${item}/${name}`), body);
  return { c, ws, catalogue, designed, lock, loc, add, op };
}

describe('STK-16 stock by part revision, and runout', () => {
  it('lists one row per part revision with totals, and opens it filtered', async () => {
    const { c, ws, catalogue, designed, lock, loc, add } = await setup();
    const shelf = await loc('Shelf');
    const bin = await loc('Bin');
    const resin = await catalogue('Runout resin', 'lot');
    await add({ part_id: resin.id, qty: '500', location_id: shelf.id });
    await add({ part_id: resin.id, qty: '300', location_id: bin.id });
    const fc = await designed('Runout FC');
    await lock(fc);
    await add({ part_id: fc.id, qty: '2', location_id: shelf.id });
    const b = (await c.post(inv(ws, `parts/${fc.id}/revisions`), {})).body.part;
    await lock(b);
    const [sn3] = await add({ part_id: fc.id, qty: '1', location_id: shelf.id });
    const washer = await catalogue('Runout washer');
    const [w] = await add({ part_id: washer.id, qty: '40', location_id: shelf.id });

    const rows = (await c.get(inv(ws, 'stock?group=1&sort=part'))).body;
    expect(rows.map((g: any) => [g.part.name, g.letter, g.total, g.items, g.codes, g.item_id, g.location, g.places])).toEqual([
      ['Runout FC', 'A', '2', 2, ['SN001', 'SN002'], null, ['Storage', 'Shelf'], 1],
      ['Runout FC', 'B', '1', 1, ['SN003'], sn3.id, ['Storage', 'Shelf'], 1],
      ['Runout resin', null, '800', 2, ['L0001', 'L0002'], null, null, 2],
      ['Runout washer', null, '40', 1, [], w.id, ['Storage', 'Shelf'], 1],
    ]);
    // Largest quantity first goes by the row's total, not its biggest item.
    expect((await c.get(inv(ws, 'stock?group=1&sort=qty'))).body.map((g: any) => g.total)).toEqual(['800', '40', '2', '1']);
    // Filters narrow the totals.
    const onShelf = (await c.get(inv(ws, `stock?group=1&sort=part&location=${shelf.id}`))).body;
    expect(onShelf.find((g: any) => g.part.name === 'Runout resin')).toMatchObject({ total: '500', items: 1, codes: ['L0001'] });
    expect((await c.get(inv(ws, 'stock?group=1&q=L0002'))).body.map((g: any) => [g.part.name, g.total])).toEqual([['Runout resin', '300']]);

    // A row opened: one revision, the list's filters, but what's available and the runout
    // are the revision's whole stock.
    const revA = fc.revisions[0].id;
    const a = (await c.get(inv(ws, `parts/${fc.id}/stock?rev=${revA}`))).body;
    expect([a.available, a.items.map((v: any) => v.item.serial), a.unit]).toEqual(['2', ['SN001', 'SN002'], 'ea']);
    const r = (await c.get(inv(ws, `parts/${resin.id}/stock?location=${shelf.id}`))).body;
    expect([r.available, r.items.map((v: any) => v.item.lot)]).toEqual(['800', ['L0001']]);
  });

  it('projects a runout date from uses and stocktakes, per revision', async () => {
    const { c, ws, catalogue, add, op } = await setup();
    const resin = await catalogue('Runout epoxy', 'lot');
    const [l1] = await add({ part_id: resin.id, qty: '500', location_id: 'root' });
    const [l2] = await add({ part_id: resin.id, qty: '300', location_id: 'root' });
    let it = (await c.get(inv(ws, `stock/${l1.id}`))).body;
    expect(it.runout).toMatchObject({ kind: 'not_enough_history', uses: 0, counts: 0 });

    expect((await op(l1.id, 'use-up', { qty: '50', reason: 'layup' })).status).toBe(200);
    expect((await op(l1.id, 'use-up', { qty: '50', reason: 'layup' })).status).toBe(200);
    // A stocktake that found 20 less than the records.
    expect((await op(l2.id, 'adjust', { qty: '280', reason: 'Cycle count' })).status).toBe(200);
    it = (await c.get(inv(ws, `stock/${l1.id}`))).body;
    // Less than a day of history reads as 120 used in a day; 680 left → about 5.7 days.
    expect(it.runout).toMatchObject({ kind: 'days', uses: 2, counts: 1 });
    expect(it.runout.days).toBeCloseTo(680 / 120, 2);
    const row = (await c.get(inv(ws, 'stock?group=1'))).body.find((g: any) => g.part.id === resin.id);
    expect(row.runout.kind).toBe('days');
    expect((await c.get(inv(ws, `parts/${resin.id}/stock`))).body.runout).toMatchObject({ kind: 'days', uses: 2, counts: 1 });

    // A stocktake that found more cancels some of that use: 100 used, 700 left → 7 days.
    expect((await op(l2.id, 'adjust', { qty: '300', reason: 'Cycle count' })).status).toBe(200);
    it = (await c.get(inv(ws, `stock/${l2.id}`))).body;
    expect(it.runout).toMatchObject({ kind: 'days', uses: 2, counts: 2 });
    expect(it.runout.days).toBeCloseTo(7, 2);
    // A stocktake that found it right still counts as one.
    expect((await op(l2.id, 'adjust', { qty: '300', reason: 'Cycle count' })).status).toBe(200);
    expect((await c.get(inv(ws, `stock/${l2.id}`))).body.runout.counts).toBe(3);

    // Used up entirely: none available.
    expect((await op(l1.id, 'use-up', { qty: '400', reason: 'layup' })).status).toBe(200);
    expect((await op(l2.id, 'use-up', { qty: '300', reason: 'layup' })).status).toBe(200);
    expect((await c.get(inv(ws, `parts/${resin.id}/stock`))).body.runout.kind).toBe('below');
  });
});
