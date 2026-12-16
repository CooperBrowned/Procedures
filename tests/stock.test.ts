import { describe, expect, it } from 'vitest';
import { Client, email, socketFactory, until, WS_BASE } from './client';

// M15: locations, stock items and every operation, history, low stock and the build check
// (§24, BOM-06).

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function setup() {
  const admin = await Client.login(email('umd.edu'));
  const ws = (await admin.post('/api/workspaces', { name: 'Stock team' })).body.id as string;
  const viewerEmail = email('umd.edu');
  await admin.post(`/api/workspaces/${ws}/members`, { email: viewerEmail, role: 'viewer' });
  const viewer = await Client.login(viewerEmail);
  const categories = [
    { id: 'l', parent_id: null, code: 'L', name: 'Launch vehicle' },
    { id: 'l-av', parent_id: 'l', code: 'AV', name: 'Avionics' },
    { id: 'g', parent_id: null, code: 'G', name: 'Ground' },
    { id: 'g-hw', parent_id: 'g', code: 'HW', name: 'Hardware' },
  ];
  expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories })).status).toBe(200);
  const c = admin;
  const part = async (body: Record<string, unknown>) => (await c.post(inv(ws, 'parts'), body)).body.part;
  const catalog = (name: string, tracking = 'none') => part({ kind: 'catalogue', name, category_id: 'g-hw', form: 'count', tracking });
  // RAW-15: a liquid is a raw material; its stock goes under Hardware unless filed elsewhere.
  const liquid = (name: string) => part({ kind: 'raw', name, category_id: 'g-hw', form: 'liquid', tracking: 'lot' });
  const designed = (name: string, tracking = 'serial') => part({ kind: 'designed', name, category_id: 'l-av', form: 'count', tracking });
  const lock = (p: any) => c.post(inv(ws, `parts/${p.id}/revisions/${p.revisions.at(-1).id}/lock`));
  const loc = async (name: string, parent_id?: string) => (await c.post(inv(ws, 'locations'), { name, parent_id })).body.location;
  const add = (body: Record<string, unknown>) => c.post(inv(ws, 'stock'), body);
  const op = (item: string, name: string, body: Record<string, unknown> = {}) => c.post(inv(ws, `stock/${item}/${name}`), body);
  const item = async (id: string) => (await c.get(inv(ws, `stock/${id}`))).body;
  return { c, admin, viewer, ws, catalog, liquid, designed, lock, loc, add, op, item };
}

describe('Stock (STK-01..14)', () => {
  it('STK-01 one root; locations nest, move without cycles, and go inactive only when empty', async () => {
    const { c, ws, loc, catalog, add } = await setup();
    const list = (await c.get(inv(ws, 'locations'))).body;
    expect(list.root).toBe('root');
    expect(list.locations.map((l: any) => l.location.id)).toEqual(['root']);
    const shop = await loc('Shop');
    const shelf = await loc('Shelf A', shop.id);
    expect((await c.patch(inv(ws, `locations/${shop.id}`), { parent_id: shelf.id })).status).toBe(400);
    expect((await c.patch(inv(ws, 'locations/root'), { inactive: true })).status).toBe(409);
    const nuts = await catalog('M3 nut');
    expect((await add({ part_id: nuts.id, qty: '100', location_id: shelf.id })).status).toBe(201);
    expect((await c.patch(inv(ws, `locations/${shelf.id}`), { inactive: true })).body.error).toMatch(/only an empty location/);
    expect((await c.patch(inv(ws, `locations/${shop.id}`), { name: 'Machine shop' })).body.location.name).toBe('Machine shop');
    const view = (await c.get(inv(ws, `locations/${shop.id}?deep=1`))).body;
    expect(view.path).toEqual(['Storage', 'Machine shop']);
    expect(view.items).toHaveLength(1);
    expect(view.items[0].location).toEqual(['Storage', 'Machine shop', 'Shelf A']);
  });

  it('STK-08 untracked stock merges with a weighted price; packs; units; STK-07 available', async () => {
    const { c, ws, catalog, liquid, add, loc } = await setup();
    const bin = await loc('Bin 1');
    const screws = await catalog('M4 screw');
    let r = await add({ part_id: screws.id, qty: '100', total_paid: '10', location_id: bin.id });
    expect(r.status).toBe(201);
    expect(r.body.items[0]).toMatchObject({ qty: '100', unit_price: '0.1', tracking: 'none' });
    r = await add({ part_id: screws.id, qty: '100', total_paid: '30', location_id: bin.id });
    expect(r.body.items).toHaveLength(1);
    expect(r.body.items[0]).toMatchObject({ qty: '200', unit_price: '0.2' });
    // Elsewhere: a second item.
    await add({ part_id: screws.id, qty: '5', location_id: 'root' });
    const s = (await c.get(inv(ws, `parts/${screws.id}/stock`))).body;
    expect(s.available).toBe('205');
    expect(s.value).toBe('40');

    // A liquid in mL with a density, and packs of a supplier listing.
    const epoxy = await liquid('Epoxy resin');
    await c.patch(inv(ws, `parts/${epoxy.id}`), { field: 'factors', value: { density: '1.2' } });
    await c.patch(inv(ws, `parts/${epoxy.id}`), {
      field: 'suppliers',
      value: [{ id: 'west', supplier: 'West', pack_amount: '500', pack_unit: 'mL', price_breaks: [{ qty: '1', usd: '40' }], preferred: true }],
    });
    r = await add({ part_id: epoxy.id, listing_id: 'west', packs: '2', total_paid: '80', location_id: bin.id, expiry: '2027-06-30' });
    expect(r.status).toBe(201);
    // RAW-15: each pack is a container, its own lot, the price split between them.
    expect(r.body.items).toHaveLength(2);
    expect(r.body.items[0]).toMatchObject({ qty: '600', lot: 'LT1', supplier: 'West', expiry: '2027-06-30', unit_price: '0.066667' });
    expect(r.body.items[1]).toMatchObject({ qty: '600', lot: 'LT2', unit_price: '0.066667' });
    // RAW-13: filed where the material's stock goes by default.
    expect(r.body.items[0].filed).toMatchObject({ category_id: 'g-hw', reserved: false });
    r = await add({ part_id: epoxy.id, qty: '0.5', unit: 'kg', location_id: bin.id });
    expect(r.body.items[0].lot).toBe('LT3');
    expect((await add({ part_id: epoxy.id, qty: '1', unit: 'parsec', location_id: bin.id })).status).toBe(400);
    expect((await add({ part_id: epoxy.id, qty: '1', location_id: bin.id, expiry: '2027-02-30' })).status).toBe(400);
    expect((await add({ part_id: screws.id, qty: '0', location_id: bin.id })).status).toBe(400);
    expect((await add({ part_id: screws.id, qty: '1', location_id: 'nowhere' })).status).toBe(404);
  });

  it('STK-09 serials SN1… on locked revisions only, continuing across revisions; PART-05', async () => {
    const { c, ws, designed, lock, add } = await setup();
    const fc = await designed('Flight computer');
    expect((await add({ part_id: fc.id, qty: '2', location_id: 'root' })).body.error).toMatch(/lock a revision first/);
    await lock(fc);
    let r = await add({ part_id: fc.id, qty: '3', location_id: 'root' });
    expect(r.body.items.map((i: any) => i.serial)).toEqual(['SN1', 'SN2', 'SN3']);
    expect((await add({ part_id: fc.id, qty: '1.5', location_id: 'root' })).status).toBe(400);
    const b = (await c.post(inv(ws, `parts/${fc.id}/revisions`), {})).body.part;
    expect((await add({ part_id: fc.id, revision_id: b.revisions[1].id, qty: '1', location_id: 'root' })).status).toBe(409);
    await lock(b);
    r = await add({ part_id: fc.id, qty: '1', location_id: 'root' });
    expect(r.body.items[0]).toMatchObject({ serial: 'SN4', revision_id: b.revisions[1].id });
    // PART-05: tracking is fixed once there's stock.
    expect((await c.patch(inv(ws, `parts/${fc.id}`), { field: 'tracking', value: 'lot' })).status).toBe(409);
  });

  it('STK-05/06 operations, never negative, reasons required; viewers can only look', async () => {
    const { c, viewer, ws, catalog, liquid, add, op, item, loc } = await setup();
    const bin = await loc('Bin');
    const ipa = await liquid('Isopropyl alcohol');
    const lot = (await add({ part_id: ipa.id, qty: '33', unit: 'g', location_id: 'root' })).body.items[0];
    // Use up more than there is: refused with the shortfall, nothing changes.
    const short = await op(lot.id, 'use-up', { qty: '40', unit: 'g', reason: 'cleaning' });
    expect(short.status).toBe(409);
    expect(short.body.error).toMatch(/Not enough stock in Isopropyl alcohol LT1: 33 available, 40 needed/);
    expect((await item(lot.id)).item.qty).toBe('33');
    expect((await op(lot.id, 'use-up', { qty: '3', unit: 'g' })).body.error).toMatch(/reason/);
    expect((await op(lot.id, 'use-up', { qty: '0.003', unit: 'kg', reason: 'cleaning' })).status).toBe(200);
    // Move part of it: a new item with the same lot at the destination.
    const moved = (await op(lot.id, 'move', { qty: '10', unit: 'g', to_location_id: bin.id })).body.items;
    expect(moved).toHaveLength(2);
    const there = moved.find((i: any) => i.location_id === bin.id);
    expect(there).toMatchObject({ qty: '10', lot: 'LT1' });
    expect((await op(lot.id, 'adjust', { qty: '19' })).body.error).toMatch(/reason/);
    expect((await op(lot.id, 'adjust', { qty: '19', reason: 'counted' })).body.items[0].qty).toBe('19');
    expect((await op(lot.id, 'split', { qty: '4' })).body.items).toHaveLength(2);
    expect((await op(there.id, 'status', { status: 'damaged' })).status).toBe(200);
    expect((await op(there.id, 'status', { status: 'scrapped' })).body.error).toMatch(/reason/);
    expect((await op(there.id, 'status', { status: 'scrapped', reason: 'water damage' })).body.items[0]).toMatchObject({ status: 'scrapped', location_id: null });
    expect((await op(there.id, 'status', { status: 'ok' })).status).toBe(400);
    expect((await viewer.post(inv(ws, `stock/${lot.id}/use-up`), { qty: '1', reason: 'x' })).status).toBe(403);
    expect((await viewer.get(inv(ws, `stock/${lot.id}`))).status).toBe(200);
    // The ledger stays verifiable (STK-11).
    expect((await c.get(inv(ws, 'ledger/verify'))).body.ok).toBe(true);
  });

  it('STK-10 install builds a contents tree; uninstall returns to a location; no cycles', async () => {
    const { designed, lock, add, op, item } = await setup();
    const rocket = await designed('Rocket');
    const bay = await designed('Avionics bay');
    const fc = await designed('Flight computer');
    for (const p of [rocket, bay, fc]) await lock(p);
    const [r1] = (await add({ part_id: rocket.id, qty: '1', location_id: 'root' })).body.items;
    const [b1] = (await add({ part_id: bay.id, qty: '1', location_id: 'root' })).body.items;
    const [f1] = (await add({ part_id: fc.id, qty: '1', location_id: 'root' })).body.items;
    expect((await op(f1.id, 'install', { parent_id: b1.id })).status).toBe(200);
    expect((await op(b1.id, 'install', { parent_id: r1.id })).status).toBe(200);
    expect((await op(r1.id, 'install', { parent_id: f1.id })).body.error).toMatch(/inside itself/);
    const tree = await item(r1.id);
    expect(tree.contents[0].item.id).toBe(b1.id);
    expect(tree.contents[0].contents[0]).toMatchObject({ item: { id: f1.id, status: 'installed' } });
    expect((await item(f1.id)).installed_chain.map((x: any) => x.item.id)).toEqual([b1.id, r1.id]);
    const out = await op(f1.id, 'uninstall', { to_location_id: 'root' });
    expect(out.body.items[0]).toMatchObject({ status: 'ok', installed_in: null, location_id: 'root' });
    // STK-12: the item's history, newest first.
    const hist = (await item(f1.id)).history;
    expect(hist.map((h: any) => h.row.ops)).toEqual(['uninstall', 'install', 'add']);
  });

  it('STK-12 history per part and location, filtered by operation; STK-02 item fields', async () => {
    const { c, ws, catalog, add, op, loc } = await setup();
    const shelf = await loc('Shelf');
    const glue = await catalog('CA glue', 'lot');
    const [g] = (await add({ part_id: glue.id, qty: '5', location_id: 'root' })).body.items;
    await op(g.id, 'move', { to_location_id: shelf.id });
    await op(g.id, 'use-up', { qty: '1', reason: 'fin fillets' });
    const byPart = (await c.get(inv(ws, `parts/${glue.id}/stock-history`))).body;
    expect(byPart.map((h: any) => h.row.ops)).toEqual(['use_up', 'move', 'add']);
    expect(byPart[1]).toMatchObject({ from: 'Storage', to: 'Storage › Shelf', serial: 'LT1' });
    expect(byPart[0].row).toMatchObject({ before_q: '5', after_q: '4', note: 'fin fillets' });
    const moves = (await c.get(inv(ws, `locations/${shelf.id}/history?op=move`))).body;
    expect(moves).toHaveLength(1);
    const edited = await c.patch(inv(ws, `stock/${g.id}`), { field: 'notes', value: 'Opened 2026-12-01' });
    expect(edited.body.item.notes).toBe('Opened 2026-12-01');
    expect((await c.patch(inv(ws, `stock/${g.id}`), { field: 'qty', value: '100' })).status).toBe(400);
  });

  it('STK-14 low stock list and projection; BOM-06 build check', async () => {
    const { c, ws, catalog, liquid, designed, add, op } = await setup();
    const cells = await catalog('18650 cell');
    await c.patch(inv(ws, `parts/${cells.id}`), { field: 'min_qty', value: '10' });
    const [it] = (await add({ part_id: cells.id, qty: '30', location_id: 'root' })).body.items;
    let s = (await c.get(inv(ws, `parts/${cells.id}/stock`))).body;
    expect(s.projection).toMatchObject({ kind: 'not_enough_history', uses: 0, counts: 0 });
    for (let i = 0; i < 3; i++) await op(it.id, 'use-up', { qty: '4', reason: 'packs' });
    s = (await c.get(inv(ws, `parts/${cells.id}/stock`))).body;
    expect(s.available).toBe('18');
    expect(s.projection.kind).toBe('days');
    let low = (await c.get(inv(ws, 'low-stock'))).body;
    expect(low.low).toEqual([]);
    expect(low.watch.map((w: any) => w.part.name)).toEqual(['18650 cell']);
    await op(it.id, 'use-up', { qty: '8', reason: 'packs' });
    low = (await c.get(inv(ws, 'low-stock'))).body;
    expect(low.low.map((w: any) => [w.part.name, w.available, w.projection.kind])).toEqual([['18650 cell', '10', 'below']]);

    // Build check: a pack needs 4 cells and 2 g of potting; 10 cells and 3 g on hand → 1.
    const wire = await liquid('Potting compound');
    await add({ part_id: wire.id, qty: '3', location_id: 'root' });
    const pack = await designed('Battery pack');
    await c.put(inv(ws, `parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), {
      lines: [
        { child_part_id: cells.id, qty: '4' },
        { child_part_id: wire.id, qty: '2', unit: 'g' },
      ],
    });
    const check = (await c.get(inv(ws, `parts/${pack.id}/revisions/${pack.revisions[0].id}/build-check?qty=3`))).body;
    expect(check.max_buildable).toBe('1');
    expect(check.lines.map((l: any) => [l.name, l.need.need, l.need.have, l.need.short])).toEqual([
      ['18650 cell', '12', '10', '2'],
      ['Potting compound', '6', '3', '3'],
    ]);
  });

  it('STK-08 3 packs of a 200 g listing for $45 → 600 g at $0.075/g (RAW-15: three containers)', async () => {
    const { c, ws, liquid, add } = await setup();
    const resin = await liquid('Casting resin');
    await c.patch(inv(ws, `parts/${resin.id}`), {
      field: 'suppliers',
      value: [{ id: 'r', supplier: 'Resin Co', pack_amount: '200', pack_unit: 'g', price_breaks: [{ qty: '1', usd: '15' }], preferred: true }],
    });
    const r = await add({ part_id: resin.id, listing_id: 'r', packs: '3', total_paid: '45', location_id: 'root' });
    expect(r.status).toBe(201);
    expect(r.body.items.map((i: any) => [i.lot, i.qty, i.unit_price, i.supplier])).toEqual([
      ['LT1', '200', '0.075', 'Resin Co'],
      ['LT2', '200', '0.075', 'Resin Co'],
      ['LT3', '200', '0.075', 'Resin Co'],
    ]);
  });

  it('STK-13 another viewer hears about a stock change at once', async () => {
    const { viewer, ws, catalog, add } = await setup();
    const bolts = await catalog('M6 bolt');
    const sock = socketFactory(viewer)(`${WS_BASE}/api/workspaces/${ws}/inv/ws`);
    const got: any[] = [];
    sock.addEventListener('message', (e: MessageEvent) => got.push(JSON.parse(String(e.data))));
    await until(() => got.some((m) => m.type === 'hello'), 5_000, 'hello');
    const t = Date.now();
    await add({ part_id: bolts.id, qty: '40', location_id: 'root' });
    const msg = await until(() => got.find((m) => m.type === 'stock'), 5_000, 'stock message');
    expect(msg.parts).toEqual([bolts.id]);
    expect(Date.now() - t).toBeLessThan(1_000);
    sock.close();
  });

  it('INV-06 lists sort by the order asked for; names and places compare naturally', async () => {
    const { c, ws, catalog, add, loc } = await setup();
    const shop = await loc('Shop');
    const shelf10 = await loc('Shelf 10', shop.id);
    const shelf2 = await loc('Shelf 2', shop.id);
    const big = await catalog('bolt 10');
    const small = await catalog('Bolt 9');
    const anchor = await catalog('Anchor');
    await add({ part_id: big.id, qty: '5', location_id: shelf2.id });
    await add({ part_id: small.id, qty: '50', location_id: shelf10.id });
    await add({ part_id: anchor.id, qty: '1', location_id: shelf10.id });

    const stock = async (sort: string) => (await c.get(inv(ws, `stock?sort=${sort}`))).body.map((v: any) => v.part.name);
    expect(await stock('new')).toEqual(['Anchor', 'Bolt 9', 'bolt 10']);
    expect(await stock('old')).toEqual(['bolt 10', 'Bolt 9', 'Anchor']);
    expect(await stock('part')).toEqual(['Anchor', 'Bolt 9', 'bolt 10']);
    expect(await stock('location')).toEqual(['bolt 10', 'Anchor', 'Bolt 9']);
    expect(await stock('qty')).toEqual(['Bolt 9', 'bolt 10', 'Anchor']);
    // An unknown order is the default.
    expect(await stock('nonsense')).toEqual(['Anchor', 'Bolt 9', 'bolt 10']);

    // A location's contents: by part name; with the places inside, by place first.
    let view = (await c.get(inv(ws, `locations/${shelf10.id}`))).body;
    expect(view.items.map((v: any) => v.part.name)).toEqual(['Anchor', 'Bolt 9']);
    view = (await c.get(inv(ws, `locations/${shop.id}?deep=1`))).body;
    expect(view.items.map((v: any) => v.location.at(-1))).toEqual(['Shelf 2', 'Shelf 10', 'Shelf 10']);
    view = (await c.get(inv(ws, `locations/${shop.id}?deep=1&sort=qty`))).body;
    expect(view.items.map((v: any) => v.item.qty)).toEqual(['50', '5', '1']);

    // A part's stock: by place.
    await add({ part_id: big.id, qty: '7', location_id: shelf10.id });
    const s = (await c.get(inv(ws, `parts/${big.id}/stock`))).body;
    expect(s.items.map((v: any) => v.location.at(-1))).toEqual(['Shelf 2', 'Shelf 10']);

    const parts = async (sort: string) => (await c.get(inv(ws, `parts?sort=${sort}`))).body.map((p: any) => p.name);
    expect(await parts('new')).toEqual(['Anchor', 'Bolt 9', 'bolt 10']);
    expect(await parts('old')).toEqual(['bolt 10', 'Bolt 9', 'Anchor']);
    expect(await parts('name')).toEqual(['Anchor', 'Bolt 9', 'bolt 10']);
    expect(await parts('name-desc')).toEqual(['bolt 10', 'Bolt 9', 'Anchor']);
    expect((await c.get(inv(ws, 'parts?sort=x%20DESC;'))).status).toBe(200);

    // Low stock: furthest below the minimum (as a share of it) first.
    await c.patch(inv(ws, `parts/${big.id}`), { field: 'min_qty', value: '100' });
    await c.patch(inv(ws, `parts/${anchor.id}`), { field: 'min_qty', value: '2' });
    const low = (await c.get(inv(ws, 'low-stock'))).body;
    expect(low.low.map((r: any) => r.part.name)).toEqual(['bolt 10', 'Anchor']);

    // The default order: what I edited most recently first, then by anyone's last edit.
    const editorEmail = email('umd.edu');
    await c.post(`/api/workspaces/${ws}/members`, { email: editorEmail, role: 'editor' });
    const editor = await Client.login(editorEmail);
    const nine = (await c.get(inv(ws, `stock?part=${small.id}`))).body[0].item.id;
    expect((await editor.patch(inv(ws, `stock/${nine}`), { field: 'notes', value: 'Checked' })).status).toBe(200);
    expect((await editor.patch(inv(ws, `parts/${big.id}`), { field: 'min_qty', value: '90' })).status).toBe(200);
    const first = async (who: Client, path: string) => (await who.get(inv(ws, path))).body[0].part.name;
    expect(await first(c, 'stock')).toBe('bolt 10');
    expect(await first(editor, 'stock')).toBe('Bolt 9');
    expect(await first(c, 'stock?sort=edited')).toBe('Bolt 9');
    expect(await first(c, 'stock?sort=mine')).toBe('bolt 10');
    const names = async (who: Client, path: string) => (await who.get(inv(ws, path))).body.map((p: any) => p.name);
    expect(await names(c, 'parts')).toEqual(['Anchor', 'bolt 10', 'Bolt 9']);
    expect(await names(editor, 'parts')).toEqual(['bolt 10', 'Anchor', 'Bolt 9']);
    expect(await names(c, 'parts?sort=edited')).toEqual(['bolt 10', 'Anchor', 'Bolt 9']);
    expect(await names(c, 'parts?sort=updated')).toEqual(['bolt 10', 'Anchor', 'Bolt 9']);
  });
});
