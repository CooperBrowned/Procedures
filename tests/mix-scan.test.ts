import { describe, expect, it } from 'vitest';
import { submit } from './fixtures';
import { editMake, inv, line, procedure, spec, start, workspace } from './make-fixtures';

// IPN-01: recipes and mixtures have their own letter (R), as designed, catalogue and raw do.
// MAKE-04: a part check on raw material records pieces in blanks, picked or scanned, and the
// completion screen starts from them rather than its own plan.

const round = (l: string, d: string) => ({ shape: 'round', l, d });

describe('Mixtures numbered apart (IPN-01)', () => {
  it('a recipe is numbered with the mixture letter, which is set until the first recipe', async () => {
    const { c, ws, part } = await workspace();
    const yy = String((await c.get(inv(ws, 'tree'))).body.tree.year).padStart(2, '0');
    const resin = await part({ kind: 'raw', name: 'Resin', form: 'liquid', tracking: 'lot' });
    expect(resin.filings[0].ipn).toMatch(/^M_\d{5}$/);
    let s = (await c.get(inv(ws, 'settings'))).body;
    expect(s).toMatchObject({ scheme: { mix_letter: 'R', raw_letter: 'M' }, mix_parts: 0 });
    expect((await c.get(inv(ws, 'tree'))).body.next_mix).toBe('R_00002_A');
    // Its own letter: not one of the others, and open while there's no recipe.
    expect((await c.patch(inv(ws, 'settings'), { mix_letter: 'S' })).status).toBe(400);
    expect((await c.patch(inv(ws, 'settings'), { mix_letter: 'x' })).status).toBe(200);
    const mix = await part({ kind: 'designed', name: 'Epoxy mix', form: 'liquid', tracking: 'none', is_mix: true });
    expect(mix.revisions[0].ipn).toBe('X_00002_A');
    const plain = await part({ kind: 'designed', name: 'Bracket', tracking: 'serial' });
    expect(plain.revisions[0].ipn).toBe('S_00003_A');
    expect(plain.category).toEqual({ year: Number(yy), category_id: 'e-pw' });
    s = (await c.get(inv(ws, 'settings'))).body;
    expect(s.mix_parts).toBe(1);
    expect((await c.patch(inv(ws, 'settings'), { mix_letter: 'R' })).body.error).toMatch(/fixed once the first recipe/);
    // Its number finds it.
    expect((await c.get(inv(ws, `ipn/${mix.revisions[0].ipn}`))).body.part_id).toBe(mix.id);
    // PART-03: a recipe lists as its own kind.
    const ids = async (k: string) => (await c.get(inv(ws, `parts?kind=${k}`))).body.map((p: any) => p.id);
    expect(await ids('recipe')).toEqual([mix.id]);
    expect(await ids('designed')).toEqual([plain.id]);
    // PART-02: designed and catalogue parts are counted; a recipe is a liquid.
    expect((await part({ kind: 'designed', name: 'Bracket', tracking: 'serial', form: 'count' })).revisions[0].form).toBe('count');
    const long = await c.post(inv(ws, 'parts'), { kind: 'designed', name: 'Harness', category_id: 'e-pw', form: 'length', tracking: 'none' });
    expect(long.status).toBe(400);
    expect(long.body.error).toMatch(/counted in whole items/);
    const wire = await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: 'Wire', category_id: 'e-pw', form: 'length', tracking: 'none' });
    expect(wire.status).toBe(400);
    expect(wire.body.error).toMatch(/catalogue part is counted.*a liquid is a raw material/);
    const counted = await c.post(inv(ws, 'parts'), { kind: 'designed', is_mix: true, name: 'Pucks', category_id: 'e-pw', form: 'count', tracking: 'none' });
    expect(counted.body.error).toMatch(/a recipe is a liquid/);
    const rev = plain.revisions[0].id;
    expect((await c.patch(inv(ws, `parts/${plain.id}`), { field: 'form', revision_id: rev, value: 'liquid' })).status).toBe(400);
    expect((await c.patch(inv(ws, `parts/${mix.id}`), { field: 'form', revision_id: mix.revisions[0].id, value: 'count' })).status).toBe(400);
    // In a CSV it's "recipe", both ways.
    const csv = (await c.get(inv(ws, 'parts?format=csv&kind=recipe'))).body as string;
    expect(csv.split('\r\n')[1]).toMatch(/^X_00002_A,Epoxy mix,recipe,A,/);
    const imp = await c.post(inv(ws, 'import'), { apply: true, category_id: 'e-pw', rows: [{ name: 'Potting mix', kind: 'Recipe', unit: 'g' }] });
    expect(imp.status).toBe(200);
    const potting = (await c.get(inv(ws, 'parts?q=potting'))).body[0];
    expect(potting).toMatchObject({ kind: 'designed', is_mix: true, form: 'liquid' });
    const refused = await c.post(inv(ws, 'import'), { apply: true, category_id: 'e-pw', rows: [{ name: 'Strap', kind: 'designed', unit: 'm' }] });
    expect(JSON.stringify(refused.body)).toMatch(/counted in whole items/);
  });
});

describe('Part checks on raw material (MAKE-04, RAW-10)', () => {
  it('pieces recorded at the part check, in blanks, are what completion starts from', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const rod = await part({ kind: 'raw', name: '6061 round', shape: 'round', tracking: 'lot' });
    // A bar (LT1) and an offcut (LT2) that the plan would take first, being smaller.
    expect((await add({ part_id: rod.id, qty: '1', size: round('914.4', '25.4') })).status).toBe(201);
    expect((await add({ part_id: rod.id, qty: '1', size: round('250', '25.4') })).status).toBe(201);
    let fin = await part({ kind: 'designed', name: 'Fin', tracking: 'serial' });
    await c.put(inv(ws, `parts/${fin.id}/revisions/${fin.revisions[0].id}/bom`), { lines: [{ child_part_id: rod.id, qty: '2', blank: round('100', '25') }] });
    fin = await lock(fin);
    const good = spec({ outputs: [line(fin, '1')] });
    const d = await procedure(c, ws, good, { part: rod.id });
    await editMake(c, d.revisionId, good);
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    const stock = (await c.get(inv(ws, `parts/${rod.id}/stock`))).body.items.map((v: any) => v.item);
    const bar = stock.find((i: any) => i.lot === 'LT1');

    // Untouched, the plan takes the offcut.
    let plan = (await c.get(`/api/runs/${runId}/make`)).body;
    expect(plan.picks[0]).toMatchObject({ source: 'plan', picks: [{ qty: '2' }] });
    expect(plan.picks[0].picks[0].item_id).not.toBe(bar.id);
    // The bar's label scanned at the step (its lot number, as the label carries), 2 blanks.
    const r = await submit(
      c,
      dev,
      runId,
      { type: 'verify.part_set', payload: { node_id: d.step, verification_id: d.partCheck!, picks: [{ code: 'lt1', qty: '2' }] } },
      { type: 'node.completed', payload: { node_id: d.step } },
    );
    expect(r.results.map((x) => x.status)).toEqual(['accepted', 'accepted']);
    plan = (await c.get(`/api/runs/${runId}/make`)).body;
    expect(plan.picks[0]).toMatchObject({ source: 'check', picks: [{ item_id: bar.id, qty: '2' }] });
    const inputs = plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks }));
    const res = await c.post(`/api/runs/${runId}/complete`, { event: dev.make(runId, { type: 'run.completed', payload: {} }), completion: { inputs, outputs: [{ index: 0, good: '1', location_id: 'root' }] } });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    // The bar was cut down where it is (914.4 − 2 × 103.175); the 250 mm piece is untouched.
    const after = (await c.get(inv(ws, `parts/${rod.id}/stock`))).body.items.map((v: any) => v.item);
    expect(Object.fromEntries(after.map((i: any) => [i.lot, i.size.l]))).toEqual({ LT1: '708.05', LT2: '250' });
  });
});
