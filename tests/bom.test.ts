import { describe, expect, it } from 'vitest';
import { Client, email } from './client';

// M14: BOMs on designed revisions — lines, pinned revisions, flags and bump, cycles, roll-ups,
// CSV export, where-used and KiCad import (§25).

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function setup() {
  const c = await Client.login(email('umd.edu'));
  const ws = (await c.post('/api/workspaces', { name: 'BOM team' })).body.id as string;
  const categories = [
    { id: 'l', parent_id: null, code: 'L', name: 'Launch vehicle' },
    { id: 'l-av', parent_id: 'l', code: 'AV', name: 'Avionics' },
    { id: 'g', parent_id: null, code: 'G', name: 'Ground' },
    { id: 'g-hw', parent_id: 'g', code: 'HW', name: 'Hardware' },
  ];
  expect((await c.put(inv(ws, 'tree'), { level_widths: [1, 2], categories })).status).toBe(200);
  const designed = async (name: string) => (await c.post(inv(ws, 'parts'), { kind: 'designed', name, category_id: 'l-av', form: 'count', tracking: 'serial' })).body.part;
  const catalogue = async (name: string, extra: Record<string, unknown> = {}) =>
    (await c.post(inv(ws, 'parts'), { kind: 'catalogue', name, category_id: 'g-hw', form: 'count', tracking: 'none', ...extra })).body.part;
  const lock = (p: any, rev = p.revisions.at(-1).id) => c.post(inv(ws, `parts/${p.id}/revisions/${rev}/lock`));
  const setBom = (p: any, lines: unknown[], rev = p.revisions.at(-1).id) => c.put(inv(ws, `parts/${p.id}/revisions/${rev}/bom`), { lines });
  const view = (p: any, rev = p.revisions.at(-1).id) => c.get(inv(ws, `parts/${p.id}/revisions/${rev}/bom`)).then((r) => r.body);
  return { c, ws, designed, catalogue, lock, setBom, view };
}

describe('BOMs (BOM-01..08)', () => {
  it('BOM-01 lines pin revisions, convert units, and refuse unknown revisions', async () => {
    const { c, ws, designed, catalogue, lock, setBom, view } = await setup();
    const board = await designed('Flight computer');
    await lock(board);
    const wire = (await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: 'Hookup wire', category_id: 'g-hw', form: 'length', tracking: 'none' })).body.part;
    const screw = await catalogue('M3 screw');
    const bay = await designed('Avionics bay');
    const r = await setBom(bay, [
      { child_part_id: board.id, qty: '1', ref_des: 'FC1' },
      { child_part_id: wire.id, qty: '300', unit: 'mm' },
      { child_part_id: screw.id, qty: '4', substitutes: [] },
    ]);
    expect(r.status).toBe(200);
    const v = await view(bay);
    expect(v.lines.map((l: any) => [l.child.name, l.line.qty, l.child.letter])).toEqual([
      ['Flight computer', '1', 'A'],
      ['Hookup wire', '0.3', ''],
      ['M3 screw', '4', ''],
    ]);
    expect(v.lines[0].line.child_revision_id).toBe(board.revisions[0].id);
    // A catalogue line can't pin a revision; a designed one can't pin one that doesn't exist.
    expect((await setBom(bay, [{ child_part_id: board.id, child_revision_id: 'nope', qty: '1' }])).status).toBe(400);
    expect((await setBom(bay, [{ child_part_id: wire.id, qty: '2', unit: 'kg' }])).status).toBe(400); // no linear density
    expect((await setBom(bay, [{ child_part_id: screw.id, qty: '0' }])).status).toBe(400);
    expect((await setBom(bay, Array.from({ length: 501 }, () => ({ child_part_id: screw.id, qty: '1' })))).status).toBe(400);
    // History records the BOM change.
    const history = (await c.get(inv(ws, `parts/${bay.id}/history`))).body;
    expect(history[0]).toMatchObject({ type: 'part.field_set', payload: { field: 'bom' } });
  });

  it('BOM-03 cycles at any depth are refused; PART-18 lock needs released children; locked BOMs are frozen', async () => {
    const { designed, lock, setBom } = await setup();
    const a = await designed('Assembly A');
    const b = await designed('Assembly B');
    expect((await setBom(a, [{ child_part_id: b.id, qty: '1' }])).status).toBe(200);
    // B's draft can't use A: A already contains B.
    expect((await setBom(b, [{ child_part_id: a.id, qty: '1' }])).status).toBe(400);
    expect((await setBom(a, [{ child_part_id: a.id, qty: '1' }])).status).toBe(400);
    // A pins B's draft Rev A, so A can't be locked until B is.
    const blocked = await lock(a);
    expect(blocked.status).toBe(400);
    expect(blocked.body.error).toMatch(/unlocked revision/);
    expect((await lock(b)).status).toBe(200);
    expect((await lock(a)).status).toBe(200);
    expect((await setBom(a, [])).status).toBe(409);
  });

  it('BOM-02 superseded children are flagged, and bump re-pins one or all lines', async () => {
    const { c, ws, designed, lock, setBom, view } = await setup();
    const child = await designed('Fin');
    await lock(child);
    const other = await designed('Rail button');
    await lock(other);
    const parent = await designed('Fin can');
    await setBom(parent, [
      { child_part_id: child.id, qty: '4' },
      { child_part_id: other.id, qty: '2' },
    ]);
    for (const p of [child, other]) {
      const b = (await c.post(inv(ws, `parts/${p.id}/revisions`), {})).body.part;
      await lock(b);
    }
    let v = await view(parent);
    expect(v.lines.map((l: any) => l.flags)).toEqual([[{ flag: 'superseded', detail: 'B' }], [{ flag: 'superseded', detail: 'B' }]]);
    const lineId = v.lines[0].line.id;
    expect((await c.post(inv(ws, `parts/${parent.id}/revisions/${parent.revisions[0].id}/bom/bump`), { line_id: lineId })).status).toBe(200);
    v = await view(parent);
    expect(v.lines.map((l: any) => l.child.letter)).toEqual(['B', 'A']);
    await c.post(inv(ws, `parts/${parent.id}/revisions/${parent.revisions[0].id}/bom/bump`), {});
    v = await view(parent);
    expect(v.lines.map((l: any) => l.child.letter)).toEqual(['B', 'B']);
    expect(v.lines.every((l: any) => l.flags.length === 0)).toBe(true);
  });

  it('BOM-05 cost and mass roll up through levels and flag what is missing; BOM-07 CSV', async () => {
    const { c, ws, designed, catalogue, lock, setBom, view } = await setup();
    const screw = await catalogue('M3 screw');
    await c.patch(inv(ws, `parts/${screw.id}`), { field: 'est_price', value: '0.25' });
    await c.patch(inv(ws, `parts/${screw.id}`), { field: 'factors', value: { unit_mass: '1.5' } });
    const kit = await catalogue('Epoxy kit');
    await c.patch(inv(ws, `parts/${kit.id}`), {
      field: 'suppliers',
      value: [{ id: 's', supplier: 'Shop', pack_amount: '1', pack_unit: 'ea', price_breaks: [{ qty: '1', usd: '12' }], preferred: true }],
    });
    const fincan = await designed('Fin can');
    await setBom(fincan, [
      { child_part_id: screw.id, qty: '4', ref_des: 'S1-S4' },
      { child_part_id: kit.id, qty: '1' },
    ]);
    await lock(fincan);
    const rocket = await designed('Rocket');
    await setBom(rocket, [{ child_part_id: fincan.id, qty: '2' }]);
    const v = await view(rocket);
    expect(v.total.cost).toBe('26'); // 2 × (4 × 0.25 + 12)
    expect(v.total.mass).toBe('12'); // only the screws have a mass…
    expect(v.total.missing_mass.map((m: any) => m.name)).toEqual(['Epoxy kit']); // …and the kit is flagged
    expect(v.total.missing_cost).toEqual([]);
    expect(v.lines[0]).toMatchObject({ unit_cost: '13', ext_cost: '26', unit_mass: null });

    const res = await c.get<string>(inv(ws, `parts/${rocket.id}/revisions/${rocket.revisions[0].id}/bom.csv?mode=indented`));
    expect(res.status).toBe(200);
    expect(res.headers.get('content-type')).toMatch(/text\/csv/);
    expect(res.headers.get('content-disposition')).toMatch(/attachment; filename="S\d\dLAV_\d{5}_A-bom-indented\.csv"/);
    const text = res.body;
    expect(text.split('\r\n')[2]).toMatch(/^2,C\d\dGHW_\d{5},M3 screw,,4,8,ea,S1-S4,0.25,2,1.5,12,$/);
    const flat = (await c.get<string>(inv(ws, `parts/${rocket.id}/revisions/${rocket.revisions[0].id}/bom.csv?mode=flat`))).body;
    expect(flat).toMatch(/Epoxy kit,,2,ea,12,24,,,mass/);

    // Where-used (PART-20): the screw is in the fin can's Rev A.
    const used = (await c.get(inv(ws, `parts/${screw.id}/where-used`))).body;
    expect(used.map((u: any) => [u.part.name, u.revisions])).toEqual([['Fin can', ['A']]]);
  });

  it('BOM-08 KiCad import: preview, create the missing parts in one category, then match by MPN', async () => {
    const { c, ws, designed, catalogue, view } = await setup();
    const existing = await catalogue('100nF 0402', { manufacturer: 'Murata', mpn: 'GRM155R71C104KA88D' });
    const board = await designed('Power board');
    const rev = board.revisions[0].id;
    const csv = [
      '"Refs","Value","Footprint","Qty","DNP","MPN","Manufacturer"',
      '"C1-C3","100n","Capacitor_SMD:C_0402_1005Metric","3","","grm155r71c104ka88d","Murata"',
      '"R1,R2","10k","Resistor_SMD:R_0603_1608Metric","2","","",""',
      '"U1","TPS62133","Package_DFN_QFN:VQFN-16","1","","TPS62133RGTR","TI"',
      '"J1","USB-C","Connector:USB_C","1","DNP","",""',
    ].join('\n');
    const url = inv(ws, `parts/${board.id}/revisions/${rev}/bom/kicad`);
    const preview = (await c.post(url, { csv })).body;
    expect(preview.to_create).toBe(2);
    expect(preview.lines.map((l: any) => [l.line.refs.join(' '), l.match?.id ?? null, l.new_name])).toEqual([
      ['C1 C2 C3', existing.id, '100n C_0402_1005Metric'],
      ['R1 R2', null, '10k R_0603_1608Metric'],
      ['U1', null, 'TPS62133 VQFN-16'],
    ]);
    // Nothing was written by the preview, and applying needs a category for the new parts.
    expect((await view(board)).lines).toEqual([]);
    expect((await c.post(url, { csv, apply: true })).status).toBe(400);
    const applied = await c.post(url, { csv, apply: true, category_id: 'g-hw' });
    expect(applied.status).toBe(200);
    expect(applied.body.created).toBe(2);
    const v = await view(board);
    expect(v.lines.map((l: any) => [l.child.name, l.line.qty, l.line.ref_des])).toEqual([
      ['100nF 0402', '3', 'C1, C2, C3'],
      ['10k R_0603_1608Metric', '2', 'R1, R2'],
      ['TPS62133 VQFN-16', '1', 'U1'],
    ]);
    // Importing again matches everything (by MPN, or by name for passives) and creates nothing.
    const again = (await c.post(url, { csv })).body;
    expect(again.to_create).toBe(0);
    expect((await c.post(url, { csv: 'Name,Value\nx,y' })).status).toBe(400);
  });
});
