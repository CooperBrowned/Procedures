import { describe, expect, it } from 'vitest';
import { submit } from './fixtures';
import { editMake, inv, line, procedure, spec, start, workspace } from './make-fixtures';

// §30 RAW-09/10: raw material on a BOM and in a procedure is a blank size and a number of blanks;
// build check, Enough for and the pick panel count what the pieces give; completion cuts them.

const round = (l: string, d: string) => ({ shape: 'round', l, d });

describe('Raw material demands (RAW-09, RAW-10)', () => {
  it('a BOM line gives a blank; cost, build check, enough-for and a run that cuts the blanks', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const rod = await part({ kind: 'raw', name: '6061 round', shape: 'round', tracking: 'lot', factors: { density: '2.7' } });
    expect((await c.patch(inv(ws, `parts/${rod.id}`), { field: 'est_price', value: '10' })).status).toBe(200);
    const screw = await part({ kind: 'catalogue', name: 'M3 screw', tracking: 'none' });
    let fin = await part({ kind: 'designed', name: 'Fin bracket', tracking: 'serial' });
    const bom = (lines: unknown[]) => c.put(inv(ws, `parts/${fin.id}/revisions/${fin.revisions[0].id}/bom`), { lines });
    // Two 36 in bars (LT1) and a 250 mm offcut (LT2).
    expect((await add({ part_id: rod.id, qty: '2', size: round('914.4', '25.4'), total_paid: '40' })).status).toBe(201);
    expect((await add({ part_id: rod.id, qty: '1', size: round('250', '25.4') })).status).toBe(201);

    // RAW-09: a raw line needs a blank of its shape and a whole number; others take none.
    expect((await bom([{ child_part_id: rod.id, qty: '2' }])).body.error).toMatch(/size of the blank/);
    expect((await bom([{ child_part_id: rod.id, qty: '2', blank: { shape: 'block', l: '1', w: '1', h: '1' } }])).status).toBe(400);
    expect((await bom([{ child_part_id: rod.id, qty: '1.5', blank: round('100', '25') }])).body.error).toMatch(/whole number/);
    expect((await bom([{ child_part_id: screw.id, qty: '2', blank: round('100', '25') }])).body.error).toMatch(/only raw-material lines/);
    let r = await bom([{ child_part_id: rod.id, qty: '2', blank: round('100', '25') }]);
    expect(r.status, JSON.stringify(r.body)).toBe(200);

    // Cost and mass per blank: π/4 × 25² × 100 mm³ × 2.7 g/cm³ = 132.536 g, at $10/kg.
    const view = (await c.get(inv(ws, `parts/${fin.id}/revisions/${fin.revisions[0].id}/bom`))).body;
    expect(view.lines[0]).toMatchObject({ unit_mass: '132.536', unit_cost: '1.32536', ext_mass: '265.072', ext_cost: '2.65072' });
    expect(view.lines[0].line.blank).toEqual(round('100', '25'));
    expect(view.lines[0].child.shape).toBe('round');
    expect(view.total).toMatchObject({ cost: '2.65072', mass: '265.072', missing_cost: [] });

    // Build check: the bars give 8 blanks each ((914.4 + 3.175) / 103.175), the offcut 2: 18.
    const check = (await c.get(inv(ws, `parts/${fin.id}/revisions/${fin.revisions[0].id}/build-check?qty=10`))).body;
    expect(check.max_buildable).toBe('9');
    expect(check.lines[0].need).toMatchObject({ blank: round('100', '25'), per_unit: '2', need: '20', have: '18', short: '2' });
    const used = (await c.get(inv(ws, `parts/${rod.id}/where-used`))).body;
    expect(used[0]).toMatchObject({ per: '2', enough_for: '9', blanks: [round('100', '25')] });

    // A procedure that also uses a 50 mm blank of it, beyond the BOM.
    fin = await lock(fin);
    const rodLine = (qty: string, blank?: unknown) => ({ ...line(rod, qty, false), ...(blank ? { blank } : {}) });
    const d = await procedure(c, ws, spec({ outputs: [line(fin, '1')], materials: [rodLine('1')] }));
    let derived = (await c.post(inv(ws, 'make/derive'), { spec: spec({ outputs: [line(fin, '1')], materials: [rodLine('1')] }) })).body;
    expect(derived.problems).toContain('Give the size of the blank cut from 6061 round.');
    const good = spec({ outputs: [line(fin, '1')], materials: [rodLine('1', round('50', '25'))] });
    derived = (await c.post(inv(ws, 'make/derive'), { spec: good })).body;
    expect(derived.problems).toEqual([]);
    expect(derived.inputs.map((i: any) => [i.qty, i.have, i.blank])).toEqual([
      ['2', '18', round('100', '25')],
      ['1', '38', round('50', '25')],
    ]);
    await editMake(c, d.revisionId, good);
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    expect((await submit(c, dev, runId, { type: 'node.completed', payload: { node_id: d.step } })).results[0]!.status).toBe('accepted');

    // RAW-10: smallest first, and the two inputs share one plan: the 250 mm offcut gives both
    // 100 mm blanks, and what's left (43.65 mm) is too short for 50, so that comes from a bar.
    const plan = (await c.get(`/api/runs/${runId}/make`)).body;
    const stock = (await c.get(inv(ws, `parts/${rod.id}/stock`))).body.items.map((v: any) => v.item);
    const bar = stock.find((i: any) => i.lot === 'LT1');
    const off = stock.find((i: any) => i.lot === 'LT2');
    expect(plan.picks[0].candidates.map((x: any) => [x.label, x.qty, x.per_piece])).toEqual([
      ['LT2', '2', 2],
      ['LT1', '16', 8],
    ]);
    expect(plan.picks.map((p: any) => p.picks)).toEqual([[{ item_id: off.id, qty: '2' }], [{ item_id: bar.id, qty: '1' }]]);
    const inputs = plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks }));
    const outputs = [{ index: 0, good: '1', location_id: 'root' }];
    const done = dev.make(runId, { type: 'run.completed', payload: {} });
    // More blanks than a piece gives: refused, nothing cut.
    const greedy = [{ ...inputs[0], picks: [{ item_id: off.id, qty: '3' }] }, inputs[1]];
    let res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: { inputs: greedy, outputs } });
    expect(res.body.error).toMatch(/LT2 gives only 2 of these blanks/);
    expect(res.status).toBe(400);
    res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: { inputs, outputs } });
    expect(res.status, JSON.stringify(res.body)).toBe(200);

    // The offcut was cut down where it is; one bar was split, its offcut LT1-1.
    const after = (await c.get(inv(ws, `parts/${rod.id}/stock`))).body.items.map((v: any) => v.item);
    const code = (i: any) => (i.piece ? `${i.lot}-${i.piece}` : i.lot);
    expect(after.map((i: any) => [code(i), i.qty, i.size.l]).sort()).toEqual([
      ['LT1', '1', '914.4'],
      ['LT1-1', '1', '861.225'],
      ['LT2', '1', '43.65'],
    ]);
    const offcut = after.find((i: any) => i.piece === 1);
    expect(offcut.unit_price).toBe('18.836942'); // 20 × 861.225 / 914.4
    const run = (await c.get(`/api/runs/${runId}`)).body.run;
    expect(run.state.completion.make.offcuts.sort()).toEqual([off.id, offcut.id].sort());
    expect(run.state.completion.make.made).toHaveLength(1);
    const hist = (await c.get(inv(ws, `stock/${off.id}/history`))).body;
    const cutRow = hist.find((h: any) => h.row.run_id === runId)?.row;
    expect(cutRow.ops).toMatch(/cut/);
    expect([JSON.parse(cutRow.size_b).l, JSON.parse(cutRow.size_a).l]).toEqual(['250', '43.65']);
    expect((await c.get(inv(ws, 'ledger/verify'))).body.ok).toBe(true);
    // What's left: 8 from the bar, 8 from LT1-1 ((861.225 + 3.175) / 103.175).
    const check2 = (await c.get(inv(ws, `parts/${fin.id}/revisions/${fin.revisions[0].id}/build-check?qty=1`))).body;
    expect(check2.lines[0].need.have).toBe('16');
  });

  it('RAW-10 pieces already the blank size are preferred, the rest ranked by cuts', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const bar = await part({ kind: 'raw', name: '6061 bar', shape: 'block', tracking: 'lot' });
    const inch = (n: number) => String(Math.round(n * 25.4 * 1e6) / 1e6);
    const block = (l: number, w: number, h: number) => ({ shape: 'block', l: inch(l), w: inch(w), h: inch(h) });
    // Four 1 × 2 × 4 blocks, one 1 × 2 × 13 bar and a 3 × 3 × 10 billet (bought in that order).
    expect((await add({ part_id: bar.id, qty: '4', size: block(1, 2, 4) })).status).toBe(201);
    expect((await add({ part_id: bar.id, qty: '1', size: block(1, 2, 13) })).status).toBe(201);
    expect((await add({ part_id: bar.id, qty: '1', size: block(3, 3, 10) })).status).toBe(201);
    let mount = await part({ kind: 'designed', name: 'Motor mount', tracking: 'serial' });
    const r = await c.put(inv(ws, `parts/${mount.id}/revisions/${mount.revisions[0].id}/bom`), { lines: [{ child_part_id: bar.id, qty: '1', blank: block(1, 2, 4) }] });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    // 4 preferred, 3 from the 13 in bar ((13 + 1/8) / (4 + 1/8)), and the billet's 2 × 1 × 2 = 4 (3 in → 1 in twice, 3 in → 2 in once, 10 in → 4 in twice).
    const check = (await c.get(inv(ws, `parts/${mount.id}/revisions/${mount.revisions[0].id}/build-check?qty=1`))).body;
    expect(check.lines[0].need).toMatchObject({ have: '11', have_preferred: '4' });
    mount = await lock(mount);
    const good = spec({ outputs: [line(mount, '6')] });
    expect((await c.post(inv(ws, 'make/derive'), { spec: good })).body.inputs[0]).toMatchObject({ qty: '6', have: '11', have_preferred: '4' });
    const d = await procedure(c, ws, good);
    await editMake(c, d.revisionId, good);
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    const { runId } = await start(c, d.revisionId, locked.body.hash);
    // Preferred first (no cuts), then the bar (one cut each), the billet (three) last.
    const plan = (await c.get(`/api/runs/${runId}/make`)).body;
    expect(plan.picks[0].candidates.map((x: any) => [x.label, x.cuts, x.qty])).toEqual([
      ['LT1', 0, '4'],
      ['LT2', 1, '3'],
      ['LT3', 3, '4'],
    ]);
    expect(plan.picks[0].picks.map((p: any) => p.qty)).toEqual(['4', '2']);
  });
});
