import { describe, expect, it } from 'vitest';
import { Client, email, sql } from './client';
import { submit } from './fixtures';
import { inv, line, procedure, spec, start, workspace } from './make-fixtures';

// M18: traceability, import and export (TRC-01..08).

const csvRows = (text: string) => text.trim().split('\r\n');

describe('Traceability (TRC-01..04)', () => {
  it('TRC-01..03 where-used, genealogy and reverse trace across a mix, a run and an install', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const cell = await part({ kind: 'catalogue', name: '18650 cell', tracking: 'lot' });
    const resin = await part({ kind: 'catalogue', name: 'Resin', form: 'liquid', tracking: 'lot' });
    const hardener = await part({ kind: 'catalogue', name: 'Hardener', form: 'liquid', tracking: 'lot' });
    let mix = await part({ kind: 'designed', name: 'Potting mix', form: 'liquid', tracking: 'none', is_mix: true });
    await c.put(inv(ws, `parts/${mix.id}/revisions/${mix.revisions[0].id}/bom`), {
      lines: [
        { child_part_id: resin.id, qty: '0.6' },
        { child_part_id: hardener.id, qty: '0.4' },
      ],
    });
    mix = await lock(mix);
    let pack = await part({ kind: 'designed', name: 'Battery pack', tracking: 'serial' });
    await c.put(inv(ws, `parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), {
      lines: [
        { child_part_id: cell.id, qty: '4' },
        { child_part_id: mix.id, child_revision_id: mix.revisions[0].id, qty: '10' },
      ],
    });
    pack = await lock(pack);
    const frame = await lock(await part({ kind: 'designed', name: 'Frame', tracking: 'serial' }));
    await add({ part_id: cell.id, qty: '10' });
    await add({ part_id: resin.id, qty: '500' });
    await add({ part_id: hardener.id, qty: '500' });
    const frameItem = (await add({ part_id: frame.id, qty: '1' })).body.items[0];

    const d = await procedure(c, ws, spec({ outputs: [line(pack, '1')] }));
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    await submit(c, dev, runId, { type: 'node.completed', payload: { node_id: d.step } });
    const plan = (await c.get(`/api/runs/${runId}/make`)).body;
    const res = await c.post(`/api/runs/${runId}/complete`, {
      event: dev.make(runId, { type: 'run.completed', payload: {} }),
      completion: {
        inputs: plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks })),
        outputs: [{ index: 0, good: '1', location_id: 'root' }],
        mixes: [{ part_id: mix.id, waste: '0' }],
      },
    });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    const packItem = (await c.get(inv(ws, `parts/${pack.id}/stock`))).body.items[0].item;
    expect((await c.post(inv(ws, `stock/${packItem.id}/install`), { parent_id: frameItem.id })).status).toBe(200);

    // TRC-01: BOMs (the pack), mixes (the potting mix) and procedures that use a part.
    expect((await c.get(inv(ws, `parts/${cell.id}/where-used`))).body.map((u: any) => [u.part.name, u.revisions])).toEqual([['Battery pack', ['A']]]);
    expect((await c.get(inv(ws, `parts/${resin.id}/where-used`))).body.map((u: any) => u.part.name)).toEqual(['Potting mix']);
    // BOM-06: what this part's stock alone would make: 6 cells left at 4 a pack → 1; a mix's
    // recipe is per unit of the mix, so 494 resin at 0.6 a unit → 823 units of mix.
    expect((await c.get(inv(ws, `parts/${cell.id}/where-used`))).body[0]).toMatchObject({ per: '4', enough_for: '1', is_mix: false });
    expect((await c.get(inv(ws, `parts/${resin.id}/where-used`))).body[0]).toMatchObject({ per: '0.6', enough_for: '823', is_mix: true });
    expect((await c.get(inv(ws, `parts/${mix.id}/where-used`))).body[0]).toMatchObject({ per: '10', enough_for: '0' });
    expect((await c.get(inv(ws, `parts/${pack.id}/procedures`))).body.map((p: any) => p.role)).toEqual(['output']);

    // TRC-02: the frame holds the pack; the pack's run used up the cells and the mix's batch.
    const g = (await c.get(inv(ws, `stock/${frameItem.id}/genealogy`))).body;
    expect(g.item.id).toBe(frameItem.id);
    expect(g.run_id).toBeNull();
    const p = g.installed[0];
    expect([p.item.id, p.run_id]).toEqual([packItem.id, runId]);
    expect(p.consumed.map((x: any) => [x.node.part.name, x.node.item.lot, x.qty]).sort()).toEqual([
      ['18650 cell', 'L0001', '4'],
      ['Hardener', 'L0001', '4'],
      ['Resin', 'L0001', '6'],
    ]);
    expect(p.batches.map((b: any) => [b.number, b.part_name, b.mixed])).toEqual([['B0001', 'Potting mix', '10']]);

    // TRC-03: the cell lot went into the run, which made the pack, which is in the frame.
    const lotItem = (await c.get(inv(ws, `parts/${cell.id}/stock`))).body.items[0].item;
    const t = (await c.get(inv(ws, `stock/${lotItem.id}/trace`))).body;
    expect(t.lot).toBe('L0001');
    const used = t.roots[0].used_in;
    expect(used.map((u: any) => [u.run_id, u.qty])).toEqual([[runId, '4']]);
    expect(used[0].made.map((m: any) => [m.item.id, m.installed_in?.item.id])).toEqual([[packItem.id, frameItem.id]]);
    // From the resin, through the batch.
    const r = (await c.get(inv(ws, `stock/${(await c.get(inv(ws, `parts/${resin.id}/stock`))).body.items[0].item.id}/trace`))).body;
    expect(r.roots[0].used_in[0].batches.map((b: any) => b.number)).toEqual(['B0001']);
    expect(r.roots[0].used_in[0].made[0].item.serial).toBe('SN001');

    // Nobody outside the workspace can read either.
    const stranger = await Client.login(email('umd.edu'), 'Stranger');
    expect((await stranger.get(inv(ws, `stock/${lotItem.id}/trace`))).status).toBe(403);
  });
});

describe('Exchange (TRC-05..08)', () => {
  it('TRC-05 parts and stock-on-hand CSV', async () => {
    const { c, ws, part, add } = await workspace();
    const res = await part({ tracking: 'none', kind: 'catalogue', name: 'Resistor, 10k', manufacturer: 'Yageo', mpn: 'RC0603FR-0710KL', parameters: [{ name: 'Resistance', value: '10000', unit: 'Ω' }] });
    const reg = await part({ tracking: 'none', kind: 'catalogue', name: '=cmd|calc', mpn: 'AMS1117' });
    await add({ part_id: res.id, qty: '100', total_paid: '2.50' });
    await add({ part_id: res.id, qty: '50' });
    const shelf = (await c.post(inv(ws, 'locations'), { name: 'Shelf B' })).body.location;
    await add({ part_id: reg.id, qty: '3', location_id: shelf.id, total_paid: '1.5' });

    const parts = await c.get(inv(ws, 'parts?format=csv'));
    expect(parts.status).toBe(200);
    expect(parts.headers.get('content-type')).toMatch(/text\/csv/);
    expect(parts.headers.get('content-disposition')).toMatch(/parts\.csv/);
    const rows = csvRows(parts.body);
    expect(rows[0]).toBe('IPN,Name,Kind,Revision,Category,Unit,Tracking,Manufacturer,MPN,Description,Suppliers,Unit price (USD),On hand,Obsolete,Resistance');
    expect(rows.slice(1)).toEqual([
      `C26EPW_00001,"Resistor, 10k",catalogue,,Electrical › Power,ea,none,Yageo,RC0603FR-0710KL,,,,150,,10000 Ω`.replace('26', String(new Date().getUTCFullYear() % 100)),
      // A leading = is neutralised (CSV injection).
      `C26EPW_00002,'=cmd|calc,catalogue,,Electrical › Power,ea,none,,AMS1117,,,,3,,`.replace('26', String(new Date().getUTCFullYear() % 100)),
    ]);
    // The list's filters apply.
    expect(csvRows((await c.get(inv(ws, 'parts?format=csv&q=ams1117'))).body)).toHaveLength(2);

    const stock = csvRows((await c.get(inv(ws, 'stock.csv'))).body);
    expect(stock[0]).toBe('IPN,Part,Revision,Serial,Lot,Quantity,Unit,Location,Status,Expiry,Supplier,Unit price (USD),Value (USD)');
    // Untracked stock of one part at one place is one item (added to), at its unit price.
    expect(stock.slice(1)).toEqual([
      `C${String(new Date().getUTCFullYear() % 100)}EPW_00001,"Resistor, 10k",,,,150,ea,Storage,ok,,,0.025,3.75`,
      `C${String(new Date().getUTCFullYear() % 100)}EPW_00002,'=cmd|calc,,,,3,ea,Storage › Shelf B,ok,,,0.5,1.5`,
    ]);
    expect(csvRows((await c.get(inv(ws, `stock.csv?location=${shelf.id}`))).body)).toHaveLength(2);
  });

  it('TRC-06 CSV import: row-numbered errors create nothing; KiCad and InvenTree rows import', async () => {
    const { c, ws } = await workspace();
    const shelf = (await c.post(inv(ws, 'locations'), { name: 'Shelf B' })).body.location;
    const count = async () => (await c.get(inv(ws, 'parts'))).body.length;

    // One bad row anywhere and nothing is made.
    const bad = await c.post(inv(ws, 'import'), {
      apply: true,
      category_id: 'e-pw',
      rows: [
        { name: 'Buck converter', mpn: 'TPS54331', qty: '5', location: 'Storage › Shelf B' },
        { name: 'Inductor', qty: 'ten', location: 'Shelf B' },
        { name: 'Cap', qty: '4', location: 'Attic' },
        { name: 'Board', kind: 'designed', category: 'Mechanical' },
      ],
    });
    expect(bad.status).toBe(422);
    expect(bad.body.errors).toEqual([
      { row: 3, error: 'quantity "ten" isn\'t a positive number' },
      { row: 4, error: 'no location "Attic"' },
      { row: 5, error: 'choose a category for "Mechanical"' },
    ]);
    expect(await count()).toBe(0);
    expect(sql(`SELECT 1 FROM audit_log WHERE action = 'inventory.imported' AND target_id = '${ws}'`)).toHaveLength(0);

    // KiCad BOM rows (the client's preset maps Value, Footprint, MPN, Qty): parts only, no stock.
    const kicad = await c.post(inv(ws, 'import'), {
      apply: true,
      category_id: 'e-pw',
      rows: [
        { name: '10k 0603', mpn: 'RC0603FR-0710KL', manufacturer: 'Yageo', description: 'R1, R2, R5' },
        { name: '100n 0402', mpn: 'GRM155R71C104KA88D', manufacturer: 'Murata' },
      ],
    });
    expect(kicad.status, JSON.stringify(kicad.body)).toBe(200);
    expect(kicad.body).toMatchObject({ created: 2, stocked: 0 });

    // InvenTree: parts with categories mapped to the tree, suppliers, then stock rows by name.
    const inventree = {
      categories: { 'Electronics/Power': 'e-pw' },
      rows: [
        { name: 'Buck converter', category: 'Electronics/Power', description: '3 A buck', tracking: 'True', supplier: 'DigiKey', sku: '296-TPS54331-ND', qty: '2', location: 'Shelf B', unit_price: '3.10' },
        { name: 'Solder', category: 'Power', unit: 'g', qty: '250', location: 'Storage/Shelf B', tracking: 'false' },
        { name: 'Buck converter', qty: '1', location: 'Storage' },
        { name: '', mpn: 'rc0603fr-0710kl', qty: '1000', location: 'Shelf B', unit_price: '0.01' },
      ],
    };
    const preview = await c.post(inv(ws, 'import'), inventree);
    expect(preview.status, JSON.stringify(preview.body)).toBe(200);
    expect(preview.body.rows.map((r: any) => [r.row, r.part.name, r.part.existing, r.qty, r.location])).toEqual([
      [2, 'Buck converter', false, '2', 'Storage › Shelf B'],
      [3, 'Solder', false, '250', 'Storage › Shelf B'],
      [4, 'Buck converter', false, '1', 'Storage'],
      [5, '10k 0603', true, '1000', 'Storage › Shelf B'],
    ]);
    expect(await count()).toBe(2);
    const done = await c.post(inv(ws, 'import'), { ...inventree, apply: true });
    expect(done.status, JSON.stringify(done.body)).toBe(200);
    expect(done.body).toMatchObject({ created: 2, stocked: 4 });
    const list = (await c.get(inv(ws, 'parts'))).body;
    const buck = list.find((p: any) => p.name === 'Buck converter');
    expect([buck.tracking, buck.category_id]).toEqual(['serial', 'e-pw']);
    const detail = (await c.get(inv(ws, `parts/${buck.id}`))).body.part;
    expect(detail.suppliers.map((s: any) => [s.supplier, s.sku])).toEqual([['DigiKey', '296-TPS54331-ND']]);
    const items = (await c.get(inv(ws, `parts/${buck.id}/stock`))).body.items;
    expect(items.map((v: any) => [v.item.serial, v.item.location_id, v.item.unit_price]).sort()).toEqual([
      ['SN001', shelf.id, '3.1'],
      ['SN002', shelf.id, '3.1'],
      ['SN003', 'root', null],
    ]);
    expect((await c.get(inv(ws, 'ledger/verify'))).body.ok).toBe(true);
    expect(sql(`SELECT 1 FROM audit_log WHERE action = 'inventory.imported' AND target_id = '${ws}'`)).toHaveLength(2);

    // Only the workspace's editors can import.
    const viewer = await Client.login(email('umd.edu'), 'Stranger');
    expect((await viewer.post(inv(ws, 'import'), { rows: [{ name: 'x' }] })).status).toBe(403);
  });

  it('TRC-06 old part numbers: kept read-only, searchable, and matched on re-import', async () => {
    const { c, ws } = await workspace();
    await c.post(inv(ws, 'locations'), { name: 'Cypress' });
    const first = await c.post(inv(ws, 'import'), {
      apply: true,
      category_id: 'e-pw',
      rows: [
        { name: 'AP400', former_ipn: 'COTS_153001', unit: 'g' },
        { name: 'Fin can', kind: 'designed', former_ipn: '27_111001_A' },
        { name: 'Too long', former_ipn: 'x'.repeat(65) },
      ],
    });
    expect(first.status).toBe(422);
    expect(first.body.errors).toEqual([{ row: 4, error: 'the old part number is longer than 64 characters' }]);
    const ok = await c.post(inv(ws, 'import'), {
      apply: true,
      category_id: 'e-pw',
      rows: [
        { name: 'AP400', former_ipn: 'COTS_153001', unit: 'g' },
        { name: 'Fin can', kind: 'designed', former_ipn: '27_111001_A' },
      ],
    });
    expect(ok.status, JSON.stringify(ok.body)).toBe(200);
    const list = (await c.get(inv(ws, 'parts'))).body;
    const ap = list.find((p: any) => p.name === 'AP400');
    const fin = (await c.get(inv(ws, `parts/${list.find((p: any) => p.name === 'Fin can').id}`))).body.part;
    expect((await c.get(inv(ws, `parts/${ap.id}`))).body.part.former_ipns).toEqual([{ ipn: 'COTS_153001' }]);
    expect(fin.former_ipns).toEqual([{ ipn: '27_111001_A', revision_id: fin.revisions[0].id }]);
    // Search finds the old number; a stock row with it (and another name) adds to the same part.
    expect((await c.get(inv(ws, 'parts?q=cots_153001'))).body.map((p: any) => p.id)).toEqual([ap.id]);
    const stock = await c.post(inv(ws, 'import'), { apply: true, rows: [{ name: 'AP 400 (renamed)', former_ipn: 'COTS_153001', qty: '4557', unit: 'g', location: 'Cypress' }] });
    expect(stock.status, JSON.stringify(stock.body)).toBe(200);
    expect(stock.body).toMatchObject({ created: 0, stocked: 1 });
    expect((await c.get(inv(ws, `parts/${ap.id}/stock`))).body.items).toHaveLength(1);
  });

  it('TRC-07 bundles: new numbers, category prompts, MPN reuse, source recorded', async () => {
    const { c, ws, part, lock } = await workspace();
    const nut = await part({ tracking: 'none', kind: 'catalogue', name: 'M3 nut', mpn: 'DIN934-M3' });
    const fet = await part({ tracking: 'none', kind: 'catalogue', name: 'MOSFET', mpn: 'IRLZ44N' });
    let board = await part({ kind: 'designed', name: 'Driver board', tracking: 'serial' });
    await c.put(inv(ws, `parts/${board.id}/revisions/${board.revisions[0].id}/bom`), { lines: [{ child_part_id: fet.id, qty: '2', ref_des: 'Q1, Q2' }] });
    board = await lock(board);
    let unit = await part({ kind: 'designed', name: 'Motor unit', tracking: 'serial' });
    await c.put(inv(ws, `parts/${unit.id}/revisions/${unit.revisions[0].id}/bom`), {
      lines: [
        { child_part_id: board.id, child_revision_id: board.revisions[0].id, qty: '1' },
        { child_part_id: nut.id, qty: '4' },
      ],
    });
    unit = await lock(unit);

    const only = (await c.get(inv(ws, `parts/${unit.id}/bundle`))).body;
    expect(only.parts.map((p: any) => [p.name, p.bom.length])).toEqual([['Motor unit', 0]]);
    const b = (await c.get(inv(ws, `parts/${unit.id}/bundle?tree=1`))).body;
    expect(b).toMatchObject({ format: 'procedures.part-bundle', version: 1, root: unit.id, source: { workspace_id: ws } });
    expect(b.parts.map((p: any) => p.name).sort()).toEqual(['Driver board', 'M3 nut', 'MOSFET', 'Motor unit']);
    expect(b.parts.find((p: any) => p.name === 'Driver board').category).toEqual(['Electrical', 'Power']);

    // Into another workspace (same person), which already has the MOSFET under another name.
    const other = (await c.post('/api/workspaces', { name: 'Other team' })).body.id as string;
    await c.put(inv(other, 'tree'), {
      level_widths: [1, 2],
      categories: [
        { id: 'm', parent_id: null, code: 'M', name: 'Mechanical' },
        { id: 'm-fa', parent_id: 'm', code: 'FA', name: 'Fasteners' },
        { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
        { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
      ],
    });
    const mine = (await c.post(inv(other, 'parts'), { kind: 'catalogue', name: 'N-FET 55V', category_id: 'e-pw', form: 'count', tracking: 'none', mpn: 'irlz44n' })).body.part;
    const preview = (await c.post(inv(other, 'bundle'), { bundle: b })).body;
    expect(preview.ok).toBe(false);
    const byName = Object.fromEntries(preview.parts.map((p: any) => [p.name, p]));
    expect(byName.MOSFET.reuse).toMatchObject({ id: mine.id, name: 'N-FET 55V' });
    expect(byName['Driver board'].suggested_category_id).toBe('e-pw');
    expect(byName['M3 nut'].suggested_category_id).toBe('e-pw');
    // Children come before parents.
    expect(preview.parts.map((p: any) => p.name).indexOf('Driver board')).toBeLessThan(preview.parts.map((p: any) => p.name).indexOf('Motor unit'));

    const missing = await c.post(inv(other, 'bundle'), { bundle: b, apply: true, categories: { [board.id]: 'e-pw' } });
    expect(missing.status).toBe(422);
    expect(missing.body.error).toMatch(/choose a category for: (M3 nut, Motor unit|Motor unit, M3 nut)/);
    const nutSrc = b.parts.find((p: any) => p.name === 'M3 nut').id;
    const done = await c.post(inv(other, 'bundle'), { bundle: b, apply: true, categories: { [board.id]: 'e-pw', [unit.id]: 'e-pw', [nutSrc]: 'm-fa' } });
    expect(done.status, JSON.stringify(done.body)).toBe(200);
    expect(done.body).toMatchObject({ created: 3, reused: 1 });
    const root = (await c.get(inv(other, `parts/${done.body.root}`))).body;
    expect(root.part.imported_from).toEqual({ workspace_id: ws, workspace_name: '', part_id: unit.id, ipn: b.parts.find((p: any) => p.id === unit.id).ipn });
    expect(root.part.revisions.map((r: any) => [r.letter, r.locked])).toEqual([['A', false]]);
    const lines = root.part.revisions[0].bom;
    const children = await Promise.all(lines.map(async (l: any) => (await c.get(inv(other, `parts/${l.child_part_id}`))).body));
    expect(children.map((ch: any) => [ch.part.name, ch.summary.ipn.slice(0, 6)]).sort()).toEqual([
      ['Driver board', `S${String(new Date().getUTCFullYear() % 100)}EPW`],
      ['M3 nut', `C${String(new Date().getUTCFullYear() % 100)}MFA`],
    ]);
    const boardHere = children.find((ch: any) => ch.part.name === 'Driver board').part;
    expect(boardHere.revisions[0].bom.map((l: any) => [l.child_part_id, l.ref_des])).toEqual([[mine.id, 'Q1, Q2']]);

    // A bundle can't be imported back where it came from, and bad ones are refused.
    expect((await c.post(inv(ws, 'bundle'), { bundle: b })).status).toBe(409);
    expect((await c.post(inv(other, 'bundle'), { bundle: { ...b, version: 9 } })).body.error).toMatch(/version 9/);
    expect(sql(`SELECT 1 FROM audit_log WHERE action = 'part.created' AND details_json LIKE '%"from":"bundle"%' AND actor_user_id IS NOT NULL AND target_id = '${done.body.root}'`)).toHaveLength(1);
  });

  it('TRC-08 inventory settings changes and refused completions are audited', async () => {
    const { c, ws } = await workspace();
    expect((await c.patch(inv(ws, 'settings'), { number_width: 6 })).status).toBe(200);
    await c.post(inv(ws, 'year'), { year: (new Date().getUTCFullYear() % 100) + 1 });
    const actions = sql<{ action: string }>(`SELECT action FROM audit_log WHERE target_id = '${ws}' AND action LIKE 'inventory.%' ORDER BY id`).map((r) => r.action);
    expect(actions).toEqual(['inventory.categories_changed', 'inventory.scheme_changed', 'inventory.year_started']);
  });
});
