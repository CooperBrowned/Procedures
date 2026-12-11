import * as Y from 'yjs';
import { describe, expect, it } from 'vitest';
import { DraftConnection } from '../web/src/lib/editor/connection';
import type { MakeSpec } from '../web/src/lib/editor/content';
import { addNode, addVerification, nodesOf, setMake, setVerificationField } from '../web/src/lib/editor/doc';
import { uuidv7 } from '../web/src/lib/ids';
import { Client, email, socketFactory, until, WS_BASE } from './client';
import { device, submit } from './fixtures';

// M16: procedures that make and use parts (MAKE-01..11, INV-02).

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function workspace() {
  const c = await Client.login(email('umd.edu'), 'Maker');
  const ws = (await c.post('/api/workspaces', { name: 'Build shop' })).body.id as string;
  await c.put(inv(ws, 'tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
    ],
  });
  const part = async (body: Record<string, unknown>) => {
    const r = await c.post(inv(ws, 'parts'), { category_id: 'e-pw', form: 'count', ...body });
    if (r.status !== 201) throw new Error(JSON.stringify(r.body));
    return r.body.part;
  };
  const lock = async (p: any) => (await c.post(inv(ws, `parts/${p.id}/revisions/${p.revisions.at(-1).id}/lock`))).body.part ?? p;
  const add = (body: Record<string, unknown>) => c.post(inv(ws, 'stock'), { location_id: 'root', ...body });
  return { c, ws, part, lock, add };
}

interface Draft {
  procedureId: string;
  revisionId: string;
  step: string;
  partCheck?: string;
  numberCheck?: string;
}

/** A procedure in `ws` with one step, optional part and number checks, and a make spec. */
async function procedure(c: Client, ws: string, spec: MakeSpec, checks: { part?: string; number?: { input: string; unit: string } } = {}): Promise<Draft> {
  const procedureId = (await c.post('/api/procedures', { title: 'Build a battery pack', workspace_id: ws })).body.id as string;
  const revisionId = (await c.get(`/api/procedures/${procedureId}`)).body.revisions[0].id as string;
  const conn = new DraftConnection(`${WS_BASE}/api/revisions/${revisionId}/ws`, new Y.Doc(), socketFactory(c));
  try {
    await until(() => conn.editable, 5000, 'editable');
    const doc = conn.doc;
    const step = addNode(doc, null);
    const t = nodesOf(doc).get(step)!.get('title') as Y.Text;
    doc.transact(() => t.insert(0, 'Assemble'));
    let partCheck: string | undefined;
    let numberCheck: string | undefined;
    if (checks.part) {
      partCheck = addVerification(doc, step, 'part')!;
      setVerificationField(doc, step, partCheck, 'label', 'Cells used');
      setVerificationField(doc, step, partCheck, 'input', checks.part);
    }
    if (checks.number) {
      numberCheck = addVerification(doc, step, 'number')!;
      setVerificationField(doc, step, numberCheck, 'label', 'Wire cut');
      setVerificationField(doc, step, numberCheck, 'unit', checks.number.unit);
      setVerificationField(doc, step, numberCheck, 'input', checks.number.input);
    }
    setMake(doc, spec);
    await until(async () => !!(await c.get(`/api/revisions/${revisionId}`)).body.content.make, 5000, 'server content');
    return { procedureId, revisionId, step, partCheck, numberCheck };
  } finally {
    conn.destroy();
  }
}

async function editMake(c: Client, revisionId: string, spec: MakeSpec) {
  const conn = new DraftConnection(`${WS_BASE}/api/revisions/${revisionId}/ws`, new Y.Doc(), socketFactory(c));
  try {
    await until(() => conn.editable, 5000, 'editable');
    setMake(conn.doc, spec);
    const want = JSON.stringify(spec.outputs.map((o) => o.part_id));
    await until(async () => JSON.stringify(((await c.get(`/api/revisions/${revisionId}`)).body.content.make?.outputs ?? []).map((o: any) => o.part_id)) === want, 5000, 'make saved');
  } finally {
    conn.destroy();
  }
}

const line = (p: any, qty: string, rev = true) => ({ part_id: p.id, revision_id: rev ? p.revisions.at(-1).id : null, qty, name: p.name, ipn: '' });
const spec = (s: Partial<MakeSpec>): MakeSpec => ({ outputs: [], materials: [], installs: [], uninstalls: [], ...s });

async function start(c: Client, revisionId: string, hash: string) {
  const dev = device();
  const runId = uuidv7();
  const created = dev.make(runId, { type: 'run.created', payload: { revision_id: revisionId, content_hash: hash, name: 'Pack run', deadline: null, assignees: [] } });
  const r = await c.post('/api/runs', { event: created });
  expect(r.status, JSON.stringify(r.body)).toBe(201);
  return { dev, runId };
}

describe('Make (MAKE-01..11)', () => {
  it('MAKE-01..08, INV-02: lock checks, part checks, pick panel, atomic and idempotent completion', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const cell = await part({ kind: 'catalogue', name: '18650 cell', tracking: 'lot' });
    const wire = await part({ kind: 'catalogue', name: 'Silicone wire', form: 'length', tracking: 'none' });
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
      number: { input: wire.id, unit: 'mm' },
    });
    let locked = await c.post(`/api/revisions/${d.revisionId}/lock`);
    expect(locked.status).toBe(409);
    expect(locked.body.error).toMatch(/Rev A of Battery pack is a draft/);
    pack = await lock(pack);
    // The editor's view: derived inputs and the build check (viewers may ask too).
    const derived = (await c.post(inv(ws, 'make/derive'), { spec: spec({ outputs: [line(pack, '2')], materials: [line(flux, '2', false)] }) })).body;
    expect(derived.inputs.map((i: any) => [i.name, i.qty, i.mode, i.short])).toEqual([
      ['18650 cell', '8', 'consume', '0'],
      ['Silicone wire', '1', 'consume', '0'],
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
    // MAKE-04/05: pick 8 cells at the step, and cut 1000 mm of wire.
    const lot = (await c.get(inv(ws, `parts/${cell.id}/stock`))).body.items[0].item;
    let r = await submit(
      c,
      dev,
      runId,
      { type: 'verify.part_set', payload: { node_id: d.step, verification_id: d.partCheck!, picks: [{ code: 'l0001', qty: '8' }] } },
      { type: 'verify.number_set', payload: { node_id: d.step, verification_id: d.numberCheck!, value: '1000' } },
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
    expect(plan.output_plan).toEqual([{ tracking: 'serial', next: 'SN001' }]);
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
    expect(res.body.error).toMatch(/Not enough stock in 18650 cell L0001: 10 available, 20 needed/);
    expect((await c.get(inv(ws, `parts/${cell.id}/stock`))).body.available).toBe('10');
    expect((await c.get(`/api/runs/${runId}`)).body.run.state.completion).toBeNull();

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

    // MAKE-10: one good pack, SN001, made by this run; the scrap is a run issue.
    const packs = (await c.get(inv(ws, `parts/${pack.id}/stock`))).body;
    expect(packs.items.map((v: any) => [v.item.serial, v.item.made_by_run])).toEqual([['SN001', runId]]);
    const run = (await c.get(`/api/runs/${runId}`)).body.run;
    expect(run.state.completion.make.made).toEqual([packs.items[0].item.id]);
    expect(run.issues).toContainEqual({ kind: 'scrapped', part_id: pack.id, name: 'Battery pack', qty: '1', reason: 'Solder bridge' });
    expect((await c.get(inv(ws, 'ledger/verify'))).body.ok).toBe(true);
    const hist = (await c.get(inv(ws, `parts/${cell.id}/stock-history`))).body;
    expect(hist[0].row).toMatchObject({ run_id: runId, note: 'Build a battery pack', before_q: '10', after_q: '2' });

    // WS-10: a procedure that references parts stays in its workspace.
    const other = (await c.post('/api/workspaces', { name: 'Elsewhere' })).body.id as string;
    const moved = await c.post(`/api/procedures/${d.procedureId}/move`, { folder_id: null, workspace_id: other });
    expect(moved.status).toBe(409);
  });

  it('MAKE-09 a run that uses a mix makes a batch record and the outputs link to it', async () => {
    const { c, ws, part, lock, add } = await workspace();
    const resin = await part({ kind: 'catalogue', name: 'Resin', form: 'liquid', tracking: 'lot' });
    const hardener = await part({ kind: 'catalogue', name: 'Hardener', form: 'liquid', tracking: 'lot' });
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
    expect(batch).toMatchObject({ number: 'B0001', part_id: mix.id, run_id: runId, mixed: '200', waste: '15', used: '185' });
    expect(batch.ingredients).toHaveLength(2);
    const fins = (await c.get(inv(ws, `parts/${fin.id}/stock`))).body.items;
    expect(fins.map((v: any) => [v.item.lot, v.item.qty, v.item.batch_id])).toEqual([['L0001', '4', outcome.batch_id]]);
  });
});
