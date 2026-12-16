import { describe, expect, it } from 'vitest';
import { Client, email } from './client';

// RAW-15/17/18 (2026-12-16): filament is untracked unless it's flight-critical; a liquid, and a
// flight-critical spool, is a lot per container, each with an empty weight that a count by
// weight takes off.

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function setup() {
  const c = await Client.login(email('umd.edu'));
  const ws = (await c.post('/api/workspaces', { name: 'Containers' })).body.id as string;
  const categories = [
    { id: 'g', parent_id: null, code: 'G', name: 'Ground' },
    { id: 'g-hw', parent_id: 'g', code: 'HW', name: 'Hardware' },
    { id: 'g-pr', parent_id: 'g', code: 'PR', name: 'Printing' },
  ];
  expect((await c.put(inv(ws, 'tree'), { level_widths: [1, 2], categories })).status).toBe(200);
  const part = async (body: Record<string, unknown>) => {
    const r = await c.post(inv(ws, 'parts'), { category_id: 'g-pr', ...body });
    expect(r.status, JSON.stringify(r.body)).toBe(201);
    return r.body.part;
  };
  const loc = async (name: string) => (await c.post(inv(ws, 'locations'), { name })).body.location;
  const add = (body: Record<string, unknown>) => c.post(inv(ws, 'stock'), body);
  const op = (item: string, name: string, body: Record<string, unknown> = {}) => c.post(inv(ws, `stock/${item}/${name}`), body);
  const stock = async (pid: string) => (await c.get(inv(ws, `parts/${pid}/stock`))).body;
  return { c, ws, part, loc, add, op, stock };
}

describe('Filament and containers (RAW-15, RAW-17, RAW-18)', () => {
  it('RAW-17 untracked filament: spools in, one quantity per place and filing, no tare', async () => {
    const { c, ws, part, loc, add, stock } = await setup();
    const petg = await part({ kind: 'raw', name: 'PETG black', form: 'filament', tracking: 'none' });
    expect(petg.tracking).toBe('none');
    const shelf = await loc('Filament shelf');
    let r = await add({ part_id: petg.id, qty: '2', unit: 'spools', total_paid: '40', location_id: shelf.id });
    expect(r.status, JSON.stringify(r.body)).toBe(201);
    expect(r.body.items[0]).toMatchObject({ qty: '2000', tracking: 'none', lot: null });
    r = await add({ part_id: petg.id, qty: '1', unit: 'spool', total_paid: '26', location_id: shelf.id });
    expect(r.body.items).toHaveLength(1);
    expect(r.body.items[0]).toMatchObject({ qty: '3000', unit_price: '0.022' });
    // Filed elsewhere, or somewhere else: its own quantity.
    r = await add({ part_id: petg.id, qty: '500', unit: 'g', location_id: shelf.id, filed: { year: (await c.get(inv(ws, 'tree'))).body.tree.year, category_id: 'g-hw', reserved: false } });
    expect(r.body.items[0].qty).toBe('500');
    expect((await stock(petg.id)).items).toHaveLength(2);
    // No containers and no empty weight for untracked filament.
    expect((await add({ part_id: petg.id, qty: '1', unit: 'spool', containers: '2', location_id: shelf.id })).status).toBe(400);
    expect((await add({ part_id: petg.id, qty: '1', unit: 'spool', tare: '200', location_id: shelf.id })).status).toBe(400);
    expect((await c.patch(inv(ws, `parts/${petg.id}`), { field: 'tare', value: '200' })).status).toBe(400);
    // Its own grams per spool; lists carry it to show spools.
    const tpu = await part({ kind: 'raw', name: 'TPU 95A', form: 'filament', tracking: 'none', factors: { spool_mass: '750' } });
    r = await add({ part_id: tpu.id, qty: '2', unit: 'spools', location_id: shelf.id });
    expect(r.body.items[0].qty).toBe('1500');
    const list = (await c.get(inv(ws, `stock?part=${tpu.id}&group=1`))).body;
    expect(JSON.stringify(list)).toContain('"spool_g":"750"');
    // Tracking: untracked or a lot per spool, never serial; fixed once there's stock.
    expect((await c.patch(inv(ws, `parts/${tpu.id}`), { field: 'tracking', value: 'lot' })).status).toBe(409);
    expect((await c.post(inv(ws, 'parts'), { kind: 'raw', name: 'PLA', category_id: 'g-pr', form: 'filament', tracking: 'serial' })).status).toBe(400);
  });

  it('RAW-17/18 flight-critical filament and liquids: a lot per container, each with its empty weight', async () => {
    const { part, loc, add } = await setup();
    const cf = await part({ kind: 'raw', name: 'CF nylon', form: 'filament', tracking: 'lot', tare: '240' });
    expect(cf).toMatchObject({ tracking: 'lot', tare: '240' });
    const dry = await loc('Dry box');
    let r = await add({ part_id: cf.id, qty: '1', unit: 'spool', containers: '3', total_paid: '150', location_id: dry.id });
    expect(r.status, JSON.stringify(r.body)).toBe(201);
    expect(r.body.items.map((i: any) => [i.lot, i.qty, i.tare, i.unit_price])).toEqual([
      ['LT1', '1000', '240', '0.05'],
      ['LT2', '1000', '240', '0.05'],
      ['LT3', '1000', '240', '0.05'],
    ]);
    // A delivery later: lots of their own, never added to the ones on the shelf.
    r = await add({ part_id: cf.id, qty: '500', containers: '1', tare: '0.2', tare_unit: 'kg', location_id: dry.id });
    expect(r.body.items.map((i: any) => [i.lot, i.tare])).toEqual([['LT4', '200']]);

    const resin = await part({ kind: 'raw', name: 'Laminating resin', form: 'liquid', tracking: 'lot' });
    r = await add({ part_id: resin.id, qty: '1', unit: 'kg', containers: '2', location_id: dry.id });
    expect(r.body.items.map((i: any) => [i.lot, i.qty, i.tare ?? null])).toEqual([
      ['LT1', '1000', null],
      ['LT2', '1000', null],
    ]);
    expect((await add({ part_id: resin.id, qty: '1', containers: '1.5', location_id: dry.id })).status).toBe(400);
    expect((await add({ part_id: resin.id, qty: '1', containers: '101', location_id: dry.id })).status).toBe(400);
  });

  it('STK-08 stock with no price paid is worth its estimated price, and says so', async () => {
    const { c, ws, part, add, stock } = await setup();
    const petg = await part({ kind: 'raw', name: 'PETG blue', form: 'filament', tracking: 'none' });
    await c.patch(inv(ws, `parts/${petg.id}`), { field: 'est_price', value: '0.02' });
    const [it] = (await add({ part_id: petg.id, qty: '2', unit: 'spools', location_id: 'root' })).body.items;
    let s = await stock(petg.id);
    expect([s.value, s.value_estimated]).toEqual(['40', true]);
    expect((await c.get(inv(ws, `stock/${it.id}`))).body.est_price).toBe('0.02');
    // Paid stock keeps what was paid; the total mixes both and still says it's partly estimated.
    await add({ part_id: petg.id, qty: '1', unit: 'spool', total_paid: '30', location_id: 'root', filed: { year: (await c.get(inv(ws, 'tree'))).body.tree.year, category_id: 'g-hw', reserved: false } });
    s = await stock(petg.id);
    expect([s.value, s.value_estimated]).toEqual(['70', true]);
    // A raw piece: its mass at the price per kg.
    const al = await part({ kind: 'raw', name: '6061 bar', shape: 'block', form: 'count', tracking: 'lot', factors: { density: '2.7' } });
    await c.patch(inv(ws, `parts/${al.id}`), { field: 'est_price', value: '10' });
    const size = { shape: 'block', l: '101.6', w: '50.8', h: '25.4' };
    const [bar] = (await add({ part_id: al.id, qty: '2', size, location_id: 'root' })).body.items;
    const est = Number((await c.get(inv(ws, `stock/${bar.id}`))).body.est_price);
    expect(est).toBeCloseTo(3.5396, 3); // 131.1 cm³ × 2.7 g/cm³ = 353.96 g at $10/kg
    expect(Number((await stock(al.id)).value)).toBeCloseTo(7.0792, 3);
  });

  it('RAW-18 a count by weight takes off the empty weight, kept with its reason', async () => {
    const { c, ws, part, loc, add, op, stock } = await setup();
    const resin = await part({ kind: 'raw', name: 'Epoxy', form: 'liquid', tracking: 'lot' });
    const shelf = await loc('Chem cabinet');
    const [can] = (await add({ part_id: resin.id, qty: '1000', location_id: shelf.id })).body.items;
    // No empty weight yet: refused, with why.
    let r = await op(can.id, 'adjust', { gross: '1200', reason: 'Spot check' });
    expect(r.status).toBe(400);
    expect(r.body.error).toMatch(/empty weight/);
    // Set on the item in any mass unit.
    r = await c.patch(inv(ws, `stock/${can.id}`), { field: 'tare', value: '0.5 lb' });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    expect(r.body.item.tare).toBe('226.796185');
    r = await c.patch(inv(ws, `stock/${can.id}`), { field: 'tare', value: '180' });
    expect(r.body.item.tare).toBe('180');
    r = await op(can.id, 'adjust', { gross: '0.95', gross_unit: 'kg', reason: 'Spot check' });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    expect(r.body.items[0].qty).toBe('770');
    const hist = (await c.get(inv(ws, `stock/${can.id}/history`))).body;
    expect(JSON.stringify(hist)).toContain('Spot check (950 g on the scale, less 180 g for the empty container)');
    // Less than the empty container, or a weight that isn't a mass.
    expect((await op(can.id, 'adjust', { gross: '100', reason: 'x' })).body.error).toMatch(/less than the empty container/);
    expect((await op(can.id, 'adjust', { gross: '1', gross_unit: 'L', reason: 'x' })).status).toBe(400);
    // Not for things that aren't containers.
    const nuts = (await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: 'M3 nut', category_id: 'g-hw', form: 'count', tracking: 'none' })).body.part;
    const [n] = (await add({ part_id: nuts.id, qty: '10', location_id: shelf.id })).body.items;
    expect((await op(n.id, 'adjust', { gross: '50', reason: 'x' })).status).toBe(400);
    expect((await c.patch(inv(ws, `stock/${n.id}`), { field: 'tare', value: '5' })).status).toBe(400);
    expect((await stock(resin.id)).available).toBe('770');
  });

  it('RAW-17 filament made lot-tracked is merged once: per place and filing, weighted price, by the app', async () => {
    const { c, ws, part, loc, add, op, stock } = await setup();
    // As every filament was before: a lot per spool.
    const pla = await part({ kind: 'raw', name: 'PLA white', form: 'filament', tracking: 'lot' });
    const a = await loc('Shelf A');
    const b = await loc('Shelf B');
    const one = (await add({ part_id: pla.id, qty: '1000', total_paid: '20', location_id: a.id })).body.items[0];
    await add({ part_id: pla.id, qty: '1000', total_paid: '30', location_id: a.id });
    await add({ part_id: pla.id, qty: '400', location_id: b.id });
    const used = (await add({ part_id: pla.id, qty: '100', location_id: b.id })).body.items[0];
    expect((await op(used.id, 'use-up', { qty: '100', reason: 'Print' })).status).toBe(200);
    expect((await c.post(inv(ws, 'test/untrack-filament'))).status).toBe(200);

    const p = (await c.get(inv(ws, `parts/${pla.id}`))).body.part;
    expect(p.tracking).toBe('none');
    const s = await stock(pla.id);
    const byPlace = Object.fromEntries(s.items.filter((v: any) => v.item.qty !== '0').map((v: any) => [v.location.at(-1), v.item]));
    expect(byPlace['Shelf A']).toMatchObject({ id: one.id, qty: '2000', tracking: 'none', unit_price: '0.025' });
    expect(byPlace['Shelf A'].lot).toBeNull();
    expect(byPlace['Shelf B']).toMatchObject({ qty: '400', tracking: 'none' });
    // What was used keeps its lot; the merge is in the history, by the app.
    expect((await c.get(inv(ws, `stock/${used.id}`))).body.item.lot).toBe('LT4');
    const hist = (await c.get(inv(ws, `stock/${one.id}/history`))).body;
    expect(hist.some((h: any) => h.row.actor === 'app' && /no longer tracked by spool/.test(h.row.note ?? ''))).toBe(true);
    const ledger = (await c.get(inv(ws, `parts/${pla.id}/history`))).body;
    expect(JSON.stringify(ledger)).toContain('"actor_user_id":"app"');
    // From now on more merges in.
    const r = await add({ part_id: pla.id, qty: '1', unit: 'spool', location_id: a.id });
    expect(r.body.items[0]).toMatchObject({ id: one.id, qty: '3000' });
  });
});
