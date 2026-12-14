import { describe, expect, it } from 'vitest';
import { submit } from './fixtures';
import { editMake, inv, line, procedure, spec, start, workspace } from './make-fixtures';

// §30 RAW-12: every raw piece is filed in a category (its part's, unless moved); a reserved
// piece is only for parts filed there or under there. Build check, Enough for and the pick
// panel skip it for anything else, and completion refuses it.

const round = (l: string, d: string) => ({ shape: 'round', l, d });

describe('Raw pieces filed and reserved (RAW-12)', () => {
  it('a reserved piece counts for its category, is skipped and refused for others', async () => {
    const { c, ws, part, lock, add } = await workspace();
    await c.put(inv(ws, 'tree'), {
      level_widths: [1, 2],
      categories: [
        { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
        { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
        { id: 'm', parent_id: null, code: 'M', name: 'Mechanical' },
        { id: 'm-fn', parent_id: 'm', code: 'FN', name: 'Fins' },
        { id: 'm-nc', parent_id: 'm', code: 'NC', name: 'Nose cone' },
        { id: 'm-sp', parent_id: 'm', code: 'SP', name: 'Spares' },
      ],
    });
    const year = (await c.get(inv(ws, 'tree'))).body.tree.year as number;
    // No default category for its pieces (RAW-13), so each lot must be given one.
    const rod = await part({ kind: 'raw', name: '6061 round', shape: 'round', tracking: 'lot', category_id: '' });
    const screw = await part({ kind: 'catalogue', name: 'M3 screw', tracking: 'none' });
    const bar = round('914.4', '25.4');
    // Only raw pieces are filed, in categories that exist.
    // A material has no category, so its pieces must be given one.
    expect(rod.filings[0]).toMatchObject({ ipn: 'M00001', category_id: '' });
    expect((await add({ part_id: rod.id, qty: '2', size: bar, filed: undefined })).body.error).toMatch(/choose the category/);
    const free = (await add({ part_id: rod.id, qty: '2', size: bar })).body.items[0];
    expect(free.filed).toEqual({ year, category_id: 'e-pw', reserved: false });
    expect((await add({ part_id: screw.id, qty: '5', filed: { year, category_id: 'm-fn', reserved: true } })).status).toBe(400);
    expect((await add({ part_id: rod.id, qty: '1', size: bar, filed: { year, category_id: 'nope', reserved: true } })).body.error).toMatch(/no such category/);
    const kept = (await add({ part_id: rod.id, qty: '1', size: bar, filed: { year, category_id: 'm-fn', reserved: true } })).body.items[0];
    expect(kept.lot).toBe('LT2');
    const view = (await c.get(inv(ws, `stock/${kept.id}`))).body;
    expect(view.filed_names).toEqual(['Mechanical', 'Fins']);
    // IPN-01: written in its code as year and codes: M00001 · 26MFN · LT2.
    expect([view.ipn, view.filed_code, view.code]).toEqual(['M00001', `${String(year).padStart(2, '0')}MFN`, 'LT2']);

    // A fin and a nose cone, each one 100 mm blank. Each bar gives 8.
    const blank = round('100', '25');
    let fin = await part({ kind: 'designed', name: 'Fin', category_id: 'm-fn', tracking: 'serial' });
    let nose = await part({ kind: 'designed', name: 'Nose cone', category_id: 'm-nc', tracking: 'serial' });
    for (const p of [fin, nose]) {
      const r = await c.put(inv(ws, `parts/${p.id}/revisions/${p.revisions[0].id}/bom`), { lines: [{ child_part_id: rod.id, qty: '1', blank }] });
      expect(r.status, JSON.stringify(r.body)).toBe(200);
    }
    const have = async (p: any) => (await c.get(inv(ws, `parts/${p.id}/revisions/${p.revisions[0].id}/build-check?qty=1`))).body.lines[0].need.have;
    expect(await have(fin)).toBe('24');
    expect(await have(nose)).toBe('16');
    // The nose cone is told the bar reserved for Fins is there, and what it would make.
    const check = async (p: any) => (await c.get(inv(ws, `parts/${p.id}/revisions/${p.revisions[0].id}/build-check?qty=1`))).body;
    const nc = await check(nose);
    expect(nc).toMatchObject({ max_buildable: '16', max_with_reserved: '24' });
    expect(nc.lines[0]).toMatchObject({ reserved_elsewhere: '8', reserved_for: [{ path: ['Mechanical', 'Fins'], qty: '8' }] });
    const fn = await check(fin);
    expect(fn.max_with_reserved).toBeNull();
    expect(fn.lines[0].reserved_elsewhere).toBeNull();
    const used = (await c.get(inv(ws, `parts/${rod.id}/where-used`))).body;
    expect(Object.fromEntries(used.map((u: any) => [u.part.name, u.enough_for]))).toEqual({ Fin: '24', 'Nose cone': '16' });

    // A run making a nose cone: the pick panel leaves the reserved bar out, and picking it
    // anyway is refused by the server.
    nose = await lock(nose);
    fin = await lock(fin);
    const good = spec({ outputs: [line(nose, '1')] });
    expect((await c.post(inv(ws, 'make/derive'), { spec: good })).body.inputs[0]).toMatchObject({ qty: '1', have: '16' });
    const d = await procedure(c, ws, good);
    await editMake(c, d.revisionId, good);
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    expect((await submit(c, dev, runId, { type: 'node.completed', payload: { node_id: d.step } })).results[0]!.status).toBe('accepted');
    const plan = (await c.get(`/api/runs/${runId}/make`)).body;
    expect(plan.picks[0].candidates.map((x: any) => x.label)).toEqual(['LT1']);
    const done = dev.make(runId, { type: 'run.completed', payload: {} });
    const outputs = [{ index: 0, good: '1', location_id: 'root' }];
    const input = (id: string) => [{ key: plan.inputs[0].key, picks: [{ item_id: id, qty: '1' }] }];
    let res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: { inputs: input(kept.id), outputs } });
    expect(res.status).toBe(409);
    expect(res.body.error).toMatch(/LT2 is reserved for parts in Mechanical › Fins/);
    res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: { inputs: input(free.id), outputs } });
    expect(res.status, JSON.stringify(res.body)).toBe(200);

    // Re-filed for the whole of Mechanical: the nose cone may use it now, recorded in its history.
    let r = await c.patch(inv(ws, `stock/${kept.id}`), { field: 'filed', value: { year, category_id: 'm', reserved: true } });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    // LT1's other bar (8), its offcut LT1-1 (811.225 mm: 7) and now LT2 (8).
    expect(await have(nose)).toBe('23');
    const hist = (await c.get(inv(ws, `stock/${kept.id}/history`))).body;
    expect(hist[0].row).toMatchObject({ ops: 'filed', note: 'Mechanical, reserved' });
    expect((await c.patch(inv(ws, `stock/${kept.id}`), { field: 'filed', value: null })).status).toBe(400);
    expect((await c.patch(inv(ws, `stock/${kept.id}`), { field: 'filed', value: { year, category_id: 'nope', reserved: false } })).status).toBe(400);

    // A category a piece is filed in can't be removed from the tree.
    r = await c.patch(inv(ws, `stock/${kept.id}`), { field: 'filed', value: { year, category_id: 'm-sp', reserved: true } });
    expect(r.status).toBe(200);
    const tree = (await c.get(inv(ws, 'tree'))).body.tree;
    const without = { level_widths: tree.level_widths, categories: tree.categories.filter((k: any) => k.id !== 'm-sp') };
    expect((await c.put(inv(ws, 'tree'), without)).status).toBe(400);

    // An offcut keeps its piece's filing.
    const cut = await c.post(inv(ws, `stock/${kept.id}/cut`), { blank, reason: 'Spare fin' });
    expect(cut.status, JSON.stringify(cut.body)).toBe(200);
    expect(cut.body.items.find((i: any) => i.id === kept.id).filed).toEqual({ year, category_id: 'm-sp', reserved: true });
  });
});
