import { describe, expect, it } from 'vitest';
import { sql } from './client';
import { submit } from './fixtures';
import { editMake, inv, line, procedure, spec, start, workspace } from './make-fixtures';

// M16: procedures that make and use parts (MAKE-01..11, INV-02).

describe('Make (MAKE-01..11)', () => {
  it('RUN-01a what a procedure makes says when its revision is superseded or the part obsolete', async () => {
    const { c, ws, part, lock } = await workspace();
    const plate = await lock(await part({ kind: 'designed', name: 'Nameplate', tracking: 'serial' }));
    const outA = line(plate, '1');
    const derive = async () => (await c.post(inv(ws, 'make/derive'), { spec: spec({ outputs: [outA] }) })).body.outputs[0];
    expect(await derive()).toMatchObject({ letter: 'A', superseded_by: null, obsolete: false });
    // Rev B, still a draft, supersedes nothing; locked, it does.
    const withB = (await c.post(inv(ws, `parts/${plate.id}/revisions`), {})).body.part;
    expect((await derive()).superseded_by).toBe(null);
    await lock(withB);
    expect(await derive()).toMatchObject({ letter: 'A', superseded_by: 'B', obsolete: false });
    expect((await c.post(inv(ws, `parts/${plate.id}/obsolete`), { value: true })).status).toBe(200);
    expect((await derive()).obsolete).toBe(true);
  });

  it('MAKE-01..08, INV-02: lock checks, part checks, pick panel, atomic and idempotent completion', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const cell = await part({ kind: 'catalogue', name: '18650 cell', tracking: 'lot' });
    const wire = await part({ kind: 'raw', name: 'Potting compound', form: 'liquid', tracking: 'lot' });
    const flux = await part({ kind: 'catalogue', name: 'Flux pen', tracking: 'none' });
    let pack = await part({ kind: 'designed', name: 'Battery pack', tracking: 'serial' });
    await c.put(inv(ws, `parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), {
      lines: [
        { child_part_id: cell.id, qty: '4' },
        { child_part_id: wire.id, qty: '0.5' },
      ],
    });
    const harness = await part({ kind: 'designed', name: 'Harness', tracking: 'serial' });
    await add({ part_id: cell.id, qty: '10' });
    await add({ part_id: wire.id, qty: '3' });
    await add({ part_id: flux.id, qty: '5' });

    // MAKE-03: a draft part revision blocks locking.
    const d = await procedure(c, ws, spec({ outputs: [line(pack, '2')], materials: [line(flux, '2', false)], build_hours: '1.5' }), {
      part: cell.id,
      number: { input: wire.id, unit: 'g' },
    });
    let locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status).toBe(409);
    expect(locked.body.error).toMatch(/Rev A of Battery pack is a draft/);
    pack = await lock(pack);
    // The editor's view: derived inputs and the build check (viewers may ask too).
    const derived = (await c.post(inv(ws, 'make/derive'), { spec: spec({ outputs: [line(pack, '2')], materials: [line(flux, '2', false)] }) })).body;
    expect(derived.inputs.map((i: any) => [i.name, i.qty, i.mode, i.short])).toEqual([
      ['18650 cell', '8', 'consume', '0'],
      ['Potting compound', '1', 'consume', '0'],
      ['Flux pen', '2', 'consume', '0'],
    ]);
    await editMake(c, d.revisionId, spec({ outputs: [line(pack, '2'), line(harness, '1')] }));
    expect((await c.post(`/api/revisions/${d.revisionId}/lock`)).body.error).toMatch(/Rev A of Harness is a draft/);
    await editMake(c, d.revisionId, spec({ outputs: [line(pack, '2')], materials: [line(flux, '2', false)], build_hours: '1.5' }));
    locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);
    const content = (await c.get(`/api/revisions/${d.revisionId}`)).body.content;
    expect(content.make.build_hours).toBe('1.5');
    // MAKE-03 prompt: the workspace knows which procedures make the pack.
    expect((await c.get(inv(ws, `parts/${pack.id}/procedures`))).body.map((p: any) => [p.title, p.role])).toEqual([['Build a battery pack', 'output']]);

    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    // MAKE-04/05: pick 8 cells at the step, and weigh out 1 g of potting compound.
    const lot = (await c.get(inv(ws, `parts/${cell.id}/stock`))).body.items[0].item;
    let r = await submit(
      c,
      dev,
      runId,
      { type: 'verify.part_set', payload: { node_id: d.step, verification_id: d.partCheck!, picks: [{ code: 'l0001', qty: '8' }] } },
      { type: 'verify.number_set', payload: { node_id: d.step, verification_id: d.numberCheck!, value: '1' } },
      { type: 'node.completed', payload: { node_id: d.step } },
    );
    expect(r.results.map((x) => x.status)).toEqual(['accepted', 'accepted', 'accepted']);
    // MAKE-07: a plain completion is refused for a run that touches stock.
    r = await submit(c, dev, runId, { type: 'run.completed', payload: {} });
    expect(r.results[0]).toMatchObject({ status: 'rejected' });
    expect(r.results[0]!.reason).toMatch(/completion screen/);

    // MAKE-06/07: the pick panel is pre-filled from the check, the linked number, then the plan.
    const plan = (await c.get(`/api/runs/${runId}/make`)).body;
    expect(plan.picks.map((p: any) => [p.source, p.picks])).toEqual([
      ['check', [{ item_id: lot.id, qty: '8' }]],
      ['number', [{ item_id: expect.any(String), qty: '1' }]],
      ['plan', [{ item_id: expect.any(String), qty: '2' }]],
    ]);
    expect(plan.output_plan).toEqual([{ tracking: 'serial', next: 'SN1' }]);
    const inputs = plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks }));
    const completion = (over: Partial<{ inputs: any[]; outputs: any[] }> = {}) => ({
      inputs,
      outputs: [{ index: 0, good: '1', scrapped: '1', reason: 'Solder bridge', location_id: 'root' }],
      ...over,
    });
    const done = dev.make(runId, { type: 'run.completed', payload: {} });

    // MAKE-08: short → refused with the shortfall, nothing posted, run still open.
    const greedy = inputs.map((i: any, k: number) => (k === 0 ? { ...i, picks: [{ item_id: lot.id, qty: '20' }] } : i));
    let res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: completion({ inputs: greedy }) });
    expect(res.status).toBe(409);
    expect(res.body.error).toMatch(/Not enough stock in 18650 cell LT1: 10 available, 20 needed/);
    expect((await c.get(inv(ws, `parts/${cell.id}/stock`))).body.available).toBe('10');
    expect((await c.get(`/api/runs/${runId}`)).body.run.state.completion).toBeNull();
    // TRC-08: the refusal is audited.
    expect(sql<{ details_json: string }>(`SELECT details_json FROM audit_log WHERE action = 'run.completion_refused' AND target_id = '${runId}'`)[0]?.details_json).toMatch(/Not enough stock/);

    // INV-02: a failure after the posting; the retry records the completion and posts nothing new.
    res = await c.req('POST', `/api/runs/${runId}/complete`, { event: done, completion: completion() }, { 'X-Test-Fail-After-Post': '1' });
    expect(res.status).toBe(500);
    expect((await c.get(inv(ws, `parts/${cell.id}/stock`))).body.available).toBe('2');
    expect((await c.get(`/api/runs/${runId}`)).body.run.state.completion).toBeNull();
    res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: completion() });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    expect(res.body.results[0].status).toBe('accepted');
    expect((await c.get(inv(ws, `parts/${cell.id}/stock`))).body.available).toBe('2');
    expect((await c.get(inv(ws, `parts/${wire.id}/stock`))).body.available).toBe('2');
    expect((await c.get(inv(ws, `parts/${flux.id}/stock`))).body.available).toBe('3');
    // A second retry is a duplicate.
    res = await c.post(`/api/runs/${runId}/complete`, { event: done, completion: completion() });
    expect(res.body.results[0].status).toBe('duplicate');

    // MAKE-10: one good pack, SN1, made by this run; the scrap is a run issue.
    const packs = (await c.get(inv(ws, `parts/${pack.id}/stock`))).body;
    expect(packs.items.map((v: any) => [v.item.serial, v.item.made_by_run])).toEqual([['SN1', runId]]);
    const run = (await c.get(`/api/runs/${runId}`)).body.run;
    expect(run.state.completion.make.made).toEqual([packs.items[0].item.id]);
    expect(run.issues).toContainEqual({ kind: 'scrapped', part_id: pack.id, name: 'Battery pack', qty: '1', reason: 'Solder bridge' });
    expect((await c.get(inv(ws, 'ledger/verify'))).body.ok).toBe(true);
    const hist = (await c.get(inv(ws, `parts/${cell.id}/stock-history`))).body;
    expect(hist[0].row).toMatchObject({ run_id: runId, note: 'Build a battery pack', before_q: '10', after_q: '2' });

    // WS-10: a procedure that references parts stays in its workspace.
    const other = (await c.post('/api/workspaces', { name: 'Elsewhere' })).body.id as string;
    const moved = await c.post(`/api/procedures/${d.procedureId}/move`, { workspace_id: other });
    expect(moved.status).toBe(409);
  });

  it('a run gets its serial numbers when it starts, so a step can have them written on the part', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const cell = await part({ kind: 'catalogue', name: '18650 cell', tracking: 'lot' });
    let pack = await part({ kind: 'designed', name: 'Battery pack', tracking: 'serial' });
    await c.put(inv(ws, `parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), { lines: [{ child_part_id: cell.id, qty: '1' }] });
    pack = await lock(pack);
    await add({ part_id: cell.id, qty: '10' });
    const d = await procedure(c, ws, spec({ outputs: [line(pack, '1')] }));
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);

    const first = await start(c, d.revisionId, locked.body.hash);
    const reserved = (await c.get(`/api/runs/${first.runId}`)).body.reserved;
    expect(reserved).toEqual([{ part_id: pack.id, name: 'Battery pack', ipn: pack.revisions.at(-1).ipn, serials: ['SN1'], lot: null }]);
    // Without the run's copy (a failed save), reading the run asks again and gets the same number.
    sql(`UPDATE runs SET reserved = NULL WHERE id = '${first.runId}'`);
    expect((await c.get(`/api/runs/${first.runId}`)).body.reserved[0].serials).toEqual(['SN1']);
    // A second run gets the next one, and so does stock added by hand.
    const second = await start(c, d.revisionId, locked.body.hash);
    expect((await c.get(`/api/runs/${second.runId}`)).body.reserved[0].serials).toEqual(['SN2']);
    expect((await c.get(inv(ws, `parts/${pack.id}/stock`))).body.next).toBe('SN3');
    // The completion screen and the posting use the run's own number, whichever finishes first.
    for (const { dev, runId } of [second, first]) {
      await submit(c, dev, runId, { type: 'node.completed', payload: { node_id: d.step } });
      const plan = (await c.get(`/api/runs/${runId}/make`)).body;
      expect(plan.output_plan).toEqual([{ tracking: 'serial', next: runId === first.runId ? 'SN1' : 'SN2' }]);
      const inputs = plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks }));
      const res = await c.post(`/api/runs/${runId}/complete`, {
        event: dev.make(runId, { type: 'run.completed', payload: {} }),
        completion: { inputs, outputs: [{ index: 0, good: '1', location_id: 'root' }] },
      });
      expect(res.status, JSON.stringify(res.body)).toBe(200);
    }
    const items = (await c.get(inv(ws, `parts/${pack.id}/stock`))).body.items.map((v: any) => [v.item.serial, v.item.made_by_run]);
    expect(items.sort()).toEqual([
      ['SN1', first.runId],
      ['SN2', second.runId],
    ]);
  });

  it('LBL-07 a label printed during a run opens the run, then the item it made, and picks it as an input', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const cell = await part({ kind: 'catalogue', name: '18650 cell', tracking: 'lot' });
    let pack = await part({ kind: 'designed', name: 'Battery pack', tracking: 'serial' });
    await c.put(inv(ws, `parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), { lines: [{ child_part_id: cell.id, qty: '1' }] });
    pack = await lock(pack);
    await add({ part_id: cell.id, qty: '10' });
    const d = await procedure(c, ws, spec({ outputs: [line(pack, '1')] }));
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    expect((await c.get(`/api/runs/${runId}`)).body.reserved[0].serials).toEqual(['SN1']);

    // Only a number reserved for that run gets a code.
    const qr = (id: string) => c.post(`/api/workspaces/${ws}/qr`, { records: [{ kind: 'made', id }] });
    expect((await qr(`${runId}/${pack.id}/SN2`)).status).toBe(404);
    expect((await qr(`not-a-run/${pack.id}/SN1`)).status).toBe(404);
    expect((await qr(`${runId}/${cell.id}/SN1`)).status).toBe(404);
    const r = await qr(`${runId}/${pack.id}/SN1`);
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const code = r.body[0].code as string;
    expect((await qr(`${runId}/${pack.id}/SN1`)).body[0].code).toBe(code);
    // Before it's made, the label opens the run.
    expect((await c.get(`/api/q/${code}`)).body).toEqual({ workspace_id: ws, kind: 'run', id: runId });

    await submit(c, dev, runId, { type: 'node.completed', payload: { node_id: d.step } });
    const plan = (await c.get(`/api/runs/${runId}/make`)).body;
    const res = await c.post(`/api/runs/${runId}/complete`, {
      event: dev.make(runId, { type: 'run.completed', payload: {} }),
      completion: { inputs: plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks })), outputs: [{ index: 0, good: '1', location_id: 'root' }] },
    });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    // Once made, it opens the item.
    const made = (await c.get(inv(ws, `parts/${pack.id}/stock`))).body.items[0].item;
    expect(made.serial).toBe('SN1');
    expect((await c.get(`/api/q/${code}`)).body).toEqual({ workspace_id: ws, kind: 'item', id: made.id });

    // Scanned at a part check of a run that uses the pack, it picks that item.
    let harness = await part({ kind: 'designed', name: 'Harness', tracking: 'serial' });
    await c.put(inv(ws, `parts/${harness.id}/revisions/${harness.revisions[0].id}/bom`), { lines: [{ child_part_id: pack.id, qty: '1' }] });
    harness = await lock(harness);
    const d2 = await procedure(c, ws, spec({ outputs: [line(harness, '1')] }), { part: pack.id });
    const locked2 = await c.post(`/api/revisions/${d2.revisionId}/lock`);
    expect(locked2.status, JSON.stringify(locked2.body)).toBe(200);
    const second = await start(c, d2.revisionId, locked2.body.hash);
    await submit(c, second.dev, second.runId, {
      type: 'verify.part_set',
      payload: { node_id: d2.step, verification_id: d2.partCheck!, picks: [{ code: `https://example.test/q/${code}`, qty: '1' }] },
    });
    const plan2 = (await c.get(`/api/runs/${second.runId}/make`)).body;
    expect(plan2.picks[0].picks.map((p: any) => p.item_id)).toEqual([made.id]);
  });

  it('MAKE-09 a run that uses a mix makes a batch record and the outputs link to it', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const resin = await part({ kind: 'raw', name: 'Resin', form: 'liquid', tracking: 'lot' });
    const hardener = await part({ kind: 'raw', name: 'Hardener', form: 'liquid', tracking: 'lot' });
    let mix = await part({ kind: 'designed', name: 'Epoxy mix', form: 'liquid', tracking: 'none', is_mix: true });
    await c.put(inv(ws, `parts/${mix.id}/revisions/${mix.revisions[0].id}/bom`), {
      lines: [
        { child_part_id: resin.id, qty: '0.6' },
        { child_part_id: hardener.id, qty: '0.4' },
      ],
    });
    mix = await lock(mix);
    let fin = await part({ kind: 'designed', name: 'Fin', tracking: 'lot' });
    await c.put(inv(ws, `parts/${fin.id}/revisions/${fin.revisions[0].id}/bom`), { lines: [{ child_part_id: mix.id, child_revision_id: mix.revisions[0].id, qty: '50' }] });
    fin = await lock(fin);
    await add({ part_id: resin.id, qty: '500' });
    await add({ part_id: hardener.id, qty: '500' });

    const d = await procedure(c, ws, spec({ outputs: [line(fin, '4')] }));
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    await submit(c, dev, runId, { type: 'node.completed', payload: { node_id: d.step } });
    const plan = (await c.get(`/api/runs/${runId}/make`)).body;
    expect(plan.inputs.map((i: any) => [i.name, i.qty, i.via_mix])).toEqual([
      ['Resin', '120', 'Epoxy mix'],
      ['Hardener', '80', 'Epoxy mix'],
    ]);
    expect(plan.mixes).toEqual([{ part_id: mix.id, name: 'Epoxy mix', mixed: '200', unit: 'g' }]);
    const res = await c.post(`/api/runs/${runId}/complete`, {
      event: dev.make(runId, { type: 'run.completed', payload: {} }),
      completion: {
        inputs: plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks })),
        outputs: [{ index: 0, good: '4', location_id: 'root' }],
        mixes: [{ part_id: mix.id, waste: '15' }],
      },
    });
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    const outcome = (await c.get(`/api/runs/${runId}`)).body.run.state.completion.make;
    const batch = (await c.get(inv(ws, `batches/${outcome.batch_id}`))).body;
    expect(batch).toMatchObject({ number: 'B1', part_id: mix.id, run_id: runId, mixed: '200', waste: '15', used: '185' });
    expect(batch.ingredients).toHaveLength(2);
    const fins = (await c.get(inv(ws, `parts/${fin.id}/stock`))).body.items;
    expect(fins.map((v: any) => [v.item.lot, v.item.qty, v.item.batch_id])).toEqual([['LT1', '4', outcome.batch_id]]);
  });
});
