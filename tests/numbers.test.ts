import { describe, expect, it } from 'vitest';
import { Client, email, sql } from './client';
import { device, lockedProcedure, startRun } from './fixtures';

// PROC-04, RUN-03b (v0.3): procedures are numbered like parts (`P00001A`), from the same
// workspace counter, and a run is its procedure revision's number and its run number
// (`P00001A RN3`), the way a stock item is its part's number and `SN4`.

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function team(name: string, admin?: Client) {
  admin ??= await Client.login(email('umd.edu'), 'Numbers Admin');
  const ws = (await admin.post('/api/workspaces', { name })).body.id as string;
  const tree = { level_widths: [1, 2], categories: [{ id: 'c-l', parent_id: null, code: 'L', name: 'Launch vehicle' }, { id: 'c-av', parent_id: 'c-l', code: 'AV', name: 'Avionics' }] };
  expect((await admin.put(inv(ws, 'tree'), tree)).status).toBe(200);
  return { admin, ws };
}

const part = (name: string) => ({ kind: 'catalogue', name, category_id: 'c-av', form: 'count', tracking: 'none' });

describe('procedure numbers (PROC-04)', () => {
  it('numbers procedures from the part counter, finds them by number, and renumbers on a move', async () => {
    const { admin, ws } = await team('Numbers team');
    const make = async (title: string) => (await admin.post('/api/procedures', { title, workspace_id: ws })).body.id as string;
    const resin = (await admin.post(inv(ws, 'parts'), part('Resin'))).body.part;
    const arm = await make('Arm altimeter');
    const pack = await make('Pack chute');
    const bolt = (await admin.post(inv(ws, 'parts'), part('Bolt'))).body.part;
    // One counter: C00001, P00002, P00003, C00004. A bare number names one thing.
    expect(JSON.stringify(resin)).toContain('C00001');
    expect((await admin.get(`/api/procedures/${arm}`)).body).toMatchObject({ code: 'P00002', former_codes: [] });
    expect((await admin.get(`/api/procedures/${pack}`)).body.code).toBe('P00003');
    expect(JSON.stringify(bolt)).toContain('C00004');
    const settings = (await admin.get(inv(ws, 'settings'))).body;
    expect(settings).toMatchObject({ parts: 2, procedures: 2, next_number: 5 });
    expect(settings.scheme.procedure_letter).toBe('P');

    // Lists carry the number and the current revision (the draft until one is locked).
    const list = async (q: string) => (await admin.get(`/api/workspaces/${ws}?q=${encodeURIComponent(q)}`)).body.procedures as any[];
    expect((await list('')).find((p) => p.id === arm)).toMatchObject({ code: 'P00002', letter: 'A' });
    // Found by number with or without revision, any case, or the bare number; titles still work.
    for (const q of ['P00002', 'p_00002_a', '2', 'altimeter']) expect((await list(q)).map((p) => p.id), q).toEqual([arm]);
    expect(await list('P00004')).toEqual([]); // that number is a part's
    const found = (await admin.get(`/api/search?q=P00003`)).body as any[];
    expect(found.map((p) => p.id)).toEqual([pack]);
    expect(found[0]).toMatchObject({ code: 'P00003', letter: 'A' });

    // The letter is fixed once a procedure is numbered; it can't be a part kind's.
    expect((await admin.patch(inv(ws, 'settings'), { procedure_letter: 'Q' })).status).toBe(409);

    // WS-10: moved, it's numbered in its new workspace and keeps the old number as a former one.
    const { ws: other } = await team('Other team', admin);
    await admin.post(inv(other, 'parts'), part('Wire'));
    expect((await admin.post(`/api/procedures/${pack}/move`, { workspace_id: other })).status).toBe(200);
    const moved = (await admin.get(`/api/procedures/${pack}`)).body;
    expect(moved).toMatchObject({ code: 'P00002', former_codes: ['P00003'] });
    const there = async (q: string) => (await admin.get(`/api/workspaces/${other}?q=${q}`)).body.procedures.map((p: any) => p.id);
    expect(await there('P00003')).toEqual([pack]);
    expect(await there('P00002')).toEqual([pack]);
    // Its old number isn't reused here.
    const next = await make('Fold shock cord');
    expect((await admin.get(`/api/procedures/${next}`)).body.code).toBe('P00005');
  });

  it('numbers procedures made before numbering, oldest first, when they are first listed', async () => {
    const { admin, ws } = await team('Old team');
    const make = async (title: string) => (await admin.post('/api/procedures', { title, workspace_id: ws })).body.id as string;
    const a = await make('First');
    const b = await make('Second');
    // As if made before migration 0013 numbered anything.
    sql(`UPDATE procedures SET code = NULL, number = NULL WHERE id IN ('${a}', '${b}')`);
    const listed = (await admin.get(`/api/workspaces/${ws}`)).body.procedures as any[];
    expect(listed.find((p) => p.id === a).code).toBe('P00003');
    expect(listed.find((p) => p.id === b).code).toBe('P00004');
  });

  it('gives a workspace whose part kinds already use P another procedure letter', async () => {
    const admin = await Client.login(email('umd.edu'));
    const ws = (await admin.post('/api/workspaces', { name: 'P parts' })).body.id as string;
    expect((await admin.patch(inv(ws, 'settings'), { procedure_letter: 'X', catalogue_letter: 'P' })).status).toBe(200);
    expect((await admin.patch(inv(ws, 'settings'), { designed_letter: 'X' })).status).toBe(400);
    const p = (await admin.post('/api/procedures', { title: 'Lettered', workspace_id: ws })).body.id;
    expect((await admin.get(`/api/procedures/${p}`)).body.code).toBe('X00001');
  });
});

describe('run numbers (RUN-03b)', () => {
  it('carry the procedure number and are found by P_… RN3, RN3 or the procedure number', async () => {
    const { admin, ws } = await team('Run numbers');
    const p = await lockedProcedure(admin, 'Ignition test');
    expect((await admin.post(`/api/procedures/${p.procedureId}/move`, { workspace_id: ws })).status).toBe(200);
    const code = (await admin.get(`/api/procedures/${p.procedureId}`)).body.code as string;
    expect(code).toBe('P00001');
    const dev = device();
    const r1 = (await startRun(admin, dev, p, { name: 'Bench' })).runId;
    const r2 = (await startRun(admin, dev, p, { name: 'Pad' })).runId;
    expect((await admin.get(`/api/runs/${r2}`)).body.summary).toMatchObject({ procedure_code: 'P00001', letter: 'A', number: 2 });

    const runs = async (q: string) => (await admin.get(`/api/workspaces/${ws}/runs?state=all&q=${encodeURIComponent(q)}`)).body.runs.map((r: any) => r.id).sort();
    expect(await runs('P00001A RN2')).toEqual([r2]);
    expect(await runs('p_00001 rn1')).toEqual([r1]);
    expect(await runs('RN2')).toEqual([r2]);
    expect(await runs('P00001')).toEqual([r1, r2].sort());
    expect(await runs('P00001B RN2')).toEqual([]);
    expect(await runs('bench')).toEqual([r1]);
    const searched = (await admin.get(`/api/runs/search?q=${encodeURIComponent('P00001A RN1')}`)).body as any[];
    expect(searched.map((r) => r.id)).toEqual([r1]);
  });
});
