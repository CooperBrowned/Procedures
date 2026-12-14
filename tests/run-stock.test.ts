import { describe, expect, it } from 'vitest';
import { submit } from './fixtures';
import { inv, line, procedure, spec, start, workspace } from './make-fixtures';

// MAKE-07/11/12: a run's stock is taken at the start (picked and cut), what was used follows what
// was made, making more than planned is confirmed, and a cancelled run gives its stock back.

const round = (l: string, d: string) => ({ shape: 'round', l, d });

async function setup() {
  const w = await workspace();
  const { c, ws, part, lock, add } = w;
  const rod = await part({ kind: 'raw', name: '6061 round', shape: 'round', tracking: 'lot' });
  const cell = await part({ kind: 'catalogue', name: '18650 cell', tracking: 'lot' });
  let fin = await part({ kind: 'designed', name: 'Fin bracket', tracking: 'serial' });
  expect(
    (
      await c.put(inv(ws, `parts/${fin.id}/revisions/${fin.revisions[0].id}/bom`), {
        lines: [
          { child_part_id: rod.id, qty: '1', blank: round('100', '25') },
          { child_part_id: cell.id, qty: '2' },
        ],
      })
    ).status,
  ).toBe(200);
  fin = await lock(fin);
  // Two 36 in bars and ten cells.
  const bars = (await add({ part_id: rod.id, qty: '2', size: round('914.4', '25.4'), total_paid: '40' })).body.items[0];
  const cells = (await add({ part_id: cell.id, qty: '10' })).body.items[0];
  const d = await procedure(c, ws, spec({ outputs: [line(fin, '2')] }));
  const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
  expect(locked.status, JSON.stringify(locked.body)).toBe(200);
  const run = async () => (await start(c, d.revisionId, locked.body.hash)) as { dev: any; runId: string };
  const stockOf = async (p: any) => (await c.get(inv(ws, `parts/${p.id}/stock`))).body;
  return { ...w, rod, cell, fin, bars, cells, d, run, stockOf };
}

describe('A run’s stock (MAKE-07, MAKE-12, MAKE-13)', () => {
  it('MAKE-12 stock is taken at the start; completion asks only for the rest, planned for what was made', async () => {
    const { c, rod, cell, bars, cells, run, stockOf, d } = await setup();
    const { dev, runId } = await run();
    let plan = (await c.get(`/api/runs/${runId}/make`)).body;
    const [blankIn, cellIn] = plan.inputs;
    expect(plan.inputs.map((i: any) => [i.name, i.qty, i.remaining, i.takeable])).toEqual([
      ['6061 round', '2', '2', true],
      ['18650 cell', '4', '4', true],
    ]);
    // Take: two blanks cut from one bar, four cells.
    const take = (inputs: unknown, take_id = crypto.randomUUID()) => c.post(`/api/runs/${runId}/take`, { take_id, inputs });
    const tid = crypto.randomUUID();
    const picks = [
      { key: blankIn.key, picks: [{ item_id: bars.id, qty: '2' }] },
      { key: cellIn.key, picks: [{ item_id: cells.id, qty: '4' }] },
    ];
    let r = await take(picks, tid);
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    expect(r.body.taken.map((t: any) => [t.key === blankIn.key ? 'blank' : 'cell', t.qty])).toEqual([
      ['blank', '1'],
      ['blank', '1'],
      ['cell', '4'],
    ]);
    // Each blank is a piece of its own, used by the run; the rest of the bar is the offcut LT1-1.
    expect(r.body.taken.slice(0, 2).map((t: any) => t.label)).toEqual(['LT1-2', 'LT1-3']);
    expect((await take(picks, tid)).body.replayed).toBe(true);
    expect((await stockOf(cell)).available).toBe('6');
    const rodStock = await stockOf(rod);
    expect(rodStock.items.map((v: any) => [v.code, v.item.qty, v.item.size.l])).toEqual(
      expect.arrayContaining([
        ['LT1', '1', '914.4'],
        ['LT1-1', '1', '708.05'],
      ]),
    );
    // Not something taken at the start, or not this run's: refused.
    expect((await take([{ key: 'use:nope::', picks: [{ item_id: cells.id, qty: '1' }] }])).status).toBe(400);

    // Everything's taken: nothing left to pick.
    plan = (await c.get(`/api/runs/${runId}/make`)).body;
    expect(plan.inputs.map((i: any) => [i.taken_qty, i.remaining])).toEqual([
      ['2', '0'],
      ['4', '0'],
    ]);
    expect(plan.picks.map((p: any) => p.picks)).toEqual([[], []]);
    // MAKE-07: 3 made (2 good, 1 scrapped): one more blank and two more cells.
    plan = (await c.get(`/api/runs/${runId}/make?made=3`)).body;
    expect(plan.inputs.map((i: any) => [i.qty, i.remaining])).toEqual([
      ['3', '1'],
      ['6', '2'],
    ]);
    expect(plan.picks[1].picks).toEqual([{ item_id: cells.id, qty: '2' }]);

    await submit(c, dev, runId, { type: 'node.completed', payload: { node_id: d.step } });
    const done = dev.make(runId, { type: 'run.completed', payload: {} });
    const out = { index: 0, good: '2', scrapped: '1', reason: 'Bent', location_id: 'root' };
    const rest = plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks }));
    // More than planned (2) needs confirming.
    let res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: { inputs: rest, outputs: [out] } });
    expect(res.status).toBe(409);
    expect(res.body.error).toMatch(/3 made, good and scrapped, is more than the 2 planned/);
    // Without the extra blank it's missing.
    res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: { inputs: [rest[1]], outputs: [out], over_plan: true } });
    expect(res.body.error).toMatch(/Pick the stock used for: 6061 round/);
    res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: { inputs: rest, outputs: [out], over_plan: true } });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    expect(res.body.results[0].status).toBe('accepted');
    expect((await stockOf(cell)).available).toBe('4');
    // Taking after completion is refused.
    expect((await take(picks)).status).toBe(409);
  });

  it('MAKE-13 cancelling gives the stock back, or scraps it line by line; un-cancelling needs it taken again', async () => {
    const { c, ws, rod, cell, bars, cells, run, stockOf } = await setup();
    const { dev, runId } = await run();
    const plan = (await c.get(`/api/runs/${runId}/make`)).body;
    const [blankIn, cellIn] = plan.inputs;
    const r = await c.post(`/api/runs/${runId}/take`, {
      take_id: crypto.randomUUID(),
      inputs: [
        { key: blankIn.key, picks: [{ item_id: bars.id, qty: '1' }] },
        { key: cellIn.key, picks: [{ item_id: cells.id, qty: '4' }] },
      ],
    });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const [blank, cellsTaken] = r.body.taken;
    expect((await stockOf(cell)).available).toBe('6');

    // A bare inactive event can't cancel it (the stock would stay out).
    let s = await submit(c, dev, runId, { type: 'run.inactive_set', payload: { inactive: true } });
    expect(s.res.status).toBe(409);
    expect(s.res.body.error).toMatch(/cancel this run from its menu/);
    // Cancel: the blank goes back as a piece of its own, the cells are scrapped.
    const cancel = dev.make(runId, { type: 'run.inactive_set', payload: { inactive: true } });
    let res = await c.post(`/api/runs/${runId}/cancel`, { event: cancel, lines: [{ id: cellsTaken.id, as: 'scrap' }] });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    expect(res.body.results[0].status).toBe('accepted');
    expect((await c.get(`/api/runs/${runId}`)).body.run.state.inactive).toBe(true);
    expect((await stockOf(cell)).available).toBe('6');
    const back = (await stockOf(rod)).items.find((v: any) => v.item.id === blank.item_id);
    expect(back.item).toMatchObject({ status: 'ok', qty: '1', size: { l: '100' } });
    // A cancelled run takes nothing; a retried cancel gives nothing back twice.
    expect((await c.post(`/api/runs/${runId}/take`, { take_id: crypto.randomUUID(), inputs: [{ key: cellIn.key, picks: [{ item_id: cells.id, qty: '1' }] }] })).status).toBe(409);
    res = await c.post(`/api/runs/${runId}/cancel`, { event: cancel, lines: [] });
    expect(res.body.results[0].status).toBe('duplicate');
    // Nor can it be completed while cancelled.
    const early = dev.make(runId, { type: 'run.completed', payload: {} });
    res = await c.post(`/api/runs/${runId}/complete`, { event: early, completion: { inputs: [], outputs: [] } });
    expect(res.status).toBe(409);
    expect(res.body.error).toMatch(/cancelled/);
    expect((await stockOf(cell)).available).toBe('6');

    // Un-cancel: open again, with nothing taken.
    s = await submit(c, dev, runId, { type: 'run.inactive_set', payload: { inactive: false } });
    expect(s.results[0].status).toBe('accepted');
    const again = (await c.get(`/api/runs/${runId}/make`)).body;
    expect(again.inputs.map((i: any) => [i.taken_qty, i.remaining])).toEqual([
      ['0', '2'],
      ['0', '4'],
    ]);
    expect((await c.get(inv(ws, 'ledger/verify'))).body.ok).toBe(true);
  });

});
