import { describe, expect, it } from 'vitest';
import { submit } from './fixtures';
import { inv, line, procedure, spec, start, workspace } from './make-fixtures';

// BOM-10: a serial part on a BOM is fitted or used up. BOM-11: parts split out of one part (an
// airbrake tube and four flaps cut from one section) share it.

async function shop() {
  const w = await workspace();
  const { c, ws, part, lock } = w;
  let section = await part({ kind: 'designed', name: 'Airbrake section', tracking: 'serial' });
  await c.patch(inv(ws, `parts/${section.id}`), { field: 'est_price', value: '100' });
  section = await lock(section);
  const sectionRev = section.revisions.at(-1).id as string;
  const bom = (p: any, lines: unknown[]) => c.put(inv(ws, `parts/${p.id}/revisions/${p.revisions.at(-1).id}/bom`), { lines });
  const split = (per: string, share: string) => ({ child_part_id: section.id, child_revision_id: sectionRev, qty: '1', split: { per, share } });
  return { ...w, section, sectionRev, bom, split };
}

async function complete(c: any, dev: any, runId: string, step: string, outputs: { index: number; good: string }[]) {
  await submit(c, dev, runId, { type: 'node.completed', payload: { node_id: step } });
  const plan = (await c.get(`/api/runs/${runId}/make`)).body;
  return c.post(`/api/runs/${runId}/complete`, {
    event: dev.make(runId, { type: 'run.completed', payload: {} }),
    completion: { inputs: plan.inputs.map((i: any, k: number) => ({ key: i.key, picks: plan.picks[k].picks })), outputs: outputs.map((o) => ({ ...o, location_id: 'root' })) },
  });
}

describe('split and used-up BOM lines (BOM-10, BOM-11)', () => {
  it('BOM-11 a tube and four flaps split out of one section share it, and a run uses one', async () => {
    const { c, ws, part, lock, add, section, bom, split } = await shop();
    let tube = await part({ kind: 'designed', name: 'Airbrake tube', tracking: 'serial' });
    let flap = await part({ kind: 'designed', name: 'Airbrake flap', tracking: 'lot' });

    // Rules: a whole number from each, a share in (0, 100].
    expect((await bom(flap, [split('2.5', '40')])).status).toBe(400);
    expect((await bom(flap, [split('4', '0')])).status).toBe(400);
    expect((await bom(flap, [split('4', '120')])).status).toBe(400);
    expect((await bom(flap, [split('4', '40'), split('2', '10')])).status).toBe(400);
    let r = await bom(tube, [split('1', '60')]);
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    r = await bom(flap, [split('4', '40')]);
    expect(r.status, JSON.stringify(r.body)).toBe(200);

    // Roll-ups carry each piece its share: a flap 10% of $100, the tube 60%.
    const fv = (await c.get(inv(ws, `parts/${flap.id}/revisions/${flap.revisions.at(-1).id}/bom`))).body;
    expect(fv.lines[0].line.split).toEqual({ per: '4', share: '40' });
    expect([fv.lines[0].ext_cost, fv.total.cost]).toEqual(['10', '10']);
    tube = await lock(tube);
    flap = await lock(flap);

    // Where used: both, with their shares; 2 sections are enough for 8 flaps and 2 tubes.
    await add({ part_id: section.id, qty: '1' });
    await add({ part_id: section.id, qty: '1' });
    const used = (await c.get(inv(ws, `parts/${section.id}/where-used`))).body;
    const of = (p: any) => used.find((u: any) => u.part.id === p.id);
    expect([of(flap).split, of(flap).enough_for]).toEqual([{ per: '4', share: '40' }, '8']);
    expect([of(tube).split, of(tube).enough_for]).toEqual([{ per: '1', share: '60' }, '2']);
    // Build check of 5 flaps: 2 sections, each giving 4.
    const check = (await c.get(inv(ws, `parts/${flap.id}/revisions/${flap.revisions.at(-1).id}/build-check?qty=5`))).body;
    expect(check.max_buildable).toBe('8');
    expect(check.lines[0].need).toMatchObject({ need: '2', split_per: '4' });

    // A procedure making the tube and its four flaps uses one section, used up, and says nothing more.
    const d = await procedure(c, ws, spec({ outputs: [line(tube, '1'), line(flap, '4')] }));
    let derived = (await c.post(inv(ws, 'make/derive'), { spec: spec({ outputs: [line(tube, '1'), line(flap, '4')] }) })).body;
    expect(derived.inputs.map((i: any) => [i.name, i.qty, i.mode, i.split])).toEqual([['Airbrake section', '1', 'consume', true]]);
    expect(derived.notes).toEqual([]);
    // Making only flaps says the split also gives a tube.
    derived = (await c.post(inv(ws, 'make/derive'), { spec: spec({ outputs: [line(flap, '8')] }) })).body;
    expect(derived.inputs.map((i: any) => [i.name, i.qty])).toEqual([['Airbrake section', '2']]);
    expect(derived.notes.join(' ')).toMatch(/Splitting Airbrake section also gives 1 Airbrake tube/);

    // The run uses up one section and makes the tube and a lot of four flaps.
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    const res = await complete(c, dev, runId, d.step, [
      { index: 0, good: '1' },
      { index: 1, good: '4' },
    ]);
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    const sections = (await c.get(inv(ws, `parts/${section.id}/stock`))).body;
    expect(sections.available).toBe('1');
    const flaps = (await c.get(inv(ws, `parts/${flap.id}/stock`))).body.items;
    expect(flaps.map((v: any) => [v.item.lot, v.item.qty, v.item.made_by_run])).toEqual([['LT1', '4', runId]]);
    // Traceability: the flaps were made from the section, not with it fitted in.
    const g = (await c.get(inv(ws, `stock/${flaps[0].item.id}/genealogy`))).body;
    expect(g.consumed.map((x: any) => x.node.part?.name)).toEqual(['Airbrake section']);
  });

  it('BOM-10 a serial part used up on the BOM is consumed; a procedure may fit it instead', async () => {
    const { c, ws, part, lock, add, section, sectionRev, bom } = await shop();
    let tube = await part({ kind: 'designed', name: 'Airbrake tube', tracking: 'serial' });
    const r = await bom(tube, [{ child_part_id: section.id, child_revision_id: sectionRev, qty: '1', used_up: true }]);
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    expect(r.body.part.revisions.at(-1).bom[0].used_up).toBe(true);
    tube = await lock(tube);
    const sectionItem = (await add({ part_id: section.id, qty: '1' })).body.items[0];

    const body = (fit?: unknown) => ({ spec: { ...spec({ outputs: [line(tube, '1')] }), ...(fit ? { fit } : {}) } });
    let derived = (await c.post(inv(ws, 'make/derive'), body())).body;
    expect(derived.inputs.map((i: any) => [i.mode, i.bom_mode])).toEqual([['consume', 'consume']]);
    derived = (await c.post(inv(ws, 'make/derive'), body([{ part_id: section.id, used_up: false }]))).body;
    expect(derived.inputs.map((i: any) => [i.mode, i.bom_mode])).toEqual([['install', 'consume']]);

    // Completing the run uses the section up: it's not installed in the tube.
    const d = await procedure(c, ws, spec({ outputs: [line(tube, '1')] }));
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status, JSON.stringify(locked.body)).toBe(200);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    const res = await complete(c, dev, runId, d.step, [{ index: 0, good: '1' }]);
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    const item = (await c.get(inv(ws, `stock/${sectionItem.id}`))).body.item;
    expect([item.status, item.installed_in ?? null]).toEqual(['consumed', null]);
  });

  it('MAKE-02 a run making two serial parts fits each one its own BOM part', async () => {
    const { c, ws, part, lock, add } = await shop();
    const bomOf = (p: any, child: any) =>
      c.put(inv(ws, `parts/${p.id}/revisions/${p.revisions.at(-1).id}/bom`), { lines: [{ child_part_id: child.id, child_revision_id: child.revisions.at(-1).id, qty: '1' }] });
    const cfBody = await lock(await part({ kind: 'designed', name: 'CF body tube', tracking: 'serial' }));
    const cfCoupler = await lock(await part({ kind: 'designed', name: 'CF coupler tube', tracking: 'serial' }));
    let body = await part({ kind: 'designed', name: 'Airbrake body tube', tracking: 'serial' });
    let coupler = await part({ kind: 'designed', name: 'Airbrake coupler tube', tracking: 'serial' });
    expect((await bomOf(body, cfBody)).status).toBe(200);
    expect((await bomOf(coupler, cfCoupler)).status).toBe(200);
    body = await lock(body);
    coupler = await lock(coupler);
    const bodyItem = (await add({ part_id: cfBody.id, qty: '1' })).body.items[0];
    const couplerItem = (await add({ part_id: cfCoupler.id, qty: '1' })).body.items[0];

    const d = await procedure(c, ws, spec({ outputs: [line(body, '1'), line(coupler, '1')] }));
    const locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    const { dev, runId } = await start(c, d.revisionId, locked.body.hash);
    const res = await complete(c, dev, runId, d.step, [
      { index: 0, good: '1' },
      { index: 1, good: '1' },
    ]);
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    const parentOf = async (id: string) => {
      const it = (await c.get(inv(ws, `stock/${id}`))).body.item;
      return (await c.get(inv(ws, `stock/${it.installed_in}`))).body.item.part_id;
    };
    expect(await parentOf(bodyItem.id)).toBe(body.id);
    expect(await parentOf(couplerItem.id)).toBe(coupler.id);

    // BOM-10: the CF tube was really cut into the airbrake tube: used up in that run instead.
    const detail = (await c.get(inv(ws, `stock/${bodyItem.id}`))).body;
    expect(detail.fitted_by_run).toBe(runId);
    const madeBody = detail.installed_chain[0].item.id;
    let r = await c.post(inv(ws, `stock/${bodyItem.id}/used-up-in-run`), {});
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const it = (await c.get(inv(ws, `stock/${bodyItem.id}`))).body;
    expect([it.item.status, it.item.installed_in ?? null, it.fitted_by_run ?? null]).toEqual(['consumed', null, null]);
    const g = (await c.get(inv(ws, `stock/${madeBody}/genealogy`))).body;
    expect(g.consumed.map((x: any) => x.node.part?.name)).toContain('CF body tube');
    expect(g.contents?.map((x: any) => x.part?.name) ?? []).not.toContain('CF body tube');
    // Only what a run fitted: twice is refused, and so is a part fitted by hand.
    expect((await c.post(inv(ws, `stock/${bodyItem.id}/used-up-in-run`), {})).status).toBe(400);
    const spare = (await add({ part_id: cfBody.id, qty: '1' })).body.items[0];
    const host = (await add({ part_id: body.id, qty: '1' })).body.items[0];
    expect((await c.post(inv(ws, `stock/${spare.id}/install`), { parent_id: host.id })).status).toBe(200);
    expect((await c.get(inv(ws, `stock/${spare.id}`))).body.fitted_by_run ?? null).toBeNull();
    r = await c.post(inv(ws, `stock/${spare.id}/used-up-in-run`), {});
    expect(r.status).toBe(400);

    // TRC-02/03: the coupler too: each tube made traces only to its own CF tube, both ways.
    expect((await c.post(inv(ws, `stock/${couplerItem.id}/used-up-in-run`), {})).status).toBe(200);
    const madeCoupler = (await c.get(inv(ws, `parts/${coupler.id}/stock`))).body.items[0].item.id;
    const from = async (made: string) => (await c.get(inv(ws, `stock/${made}/genealogy`))).body.consumed.map((x: any) => x.node.part?.name);
    expect(await from(madeBody)).toEqual(['CF body tube']);
    expect(await from(madeCoupler)).toEqual(['CF coupler tube']);
    const went = (await c.get(inv(ws, `stock/${couplerItem.id}/trace`))).body;
    expect(went.roots[0].used_in[0].made.map((m: any) => m.part?.name)).toEqual(['Airbrake coupler tube']);
  });

  it('STK-18 a stock item can be relabeled as another locked revision of its part', async () => {
    const { c, ws, part, lock, add } = await shop();
    const tube = await lock(await part({ kind: 'designed', name: 'Airbrake tube', tracking: 'serial' }));
    const item = (await add({ part_id: tube.id, qty: '1' })).body.items[0];
    const revA = tube.revisions[0];
    const draft = (await c.post(inv(ws, `parts/${tube.id}/revisions`), {})).body.part.revisions.at(-1);
    const op = (body: unknown) => c.post(inv(ws, `stock/${item.id}/revision`), body);
    // Locked only, with a reason, and not the one it is.
    expect((await op({ revision_id: draft.id, reason: 'same' })).status).toBe(400);
    const b = await lock((await c.get(inv(ws, `parts/${tube.id}`))).body.part);
    const revB = b.revisions.at(-1);
    expect((await op({ revision_id: revB.id })).status).toBe(400);
    expect((await op({ revision_id: revA.id, reason: 'same' })).status).toBe(400);
    expect((await op({ revision_id: 'nope', reason: 'same' })).status).toBe(400);
    const r = await op({ revision_id: revB.id, reason: 'Rev B only changed the drawing notes' });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const d = (await c.get(inv(ws, `stock/${item.id}`))).body;
    expect([d.item.revision_id, d.letter, d.ipn]).toEqual([revB.id, 'B', revB.ipn]);
    expect(d.history.find((h: any) => h.row.ops === 'set_revision')?.row.note).toBe('Rev A to Rev B: Rev B only changed the drawing notes');
    // Stock of Rev B counts it now.
    expect((await c.get(inv(ws, `parts/${tube.id}/stock?rev=${revB.id}`))).body.available).toBe('1');
  });
});
