import { describe, expect, it } from 'vitest';
import { Client, email } from './client';
import { device, lockedProcedure, startRun } from './fixtures';

// UI-09: Home lists what I edited or worked on last in a workspace — procedures and runs from
// `/recent`, parts and stock from the inventory's `inv/recent` — newest first, mine only.

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;
const tick = () => new Promise((r) => setTimeout(r, 5));

describe('UI-09 recent', () => {
  it('lists my own procedures, runs, parts and stock items, newest first, in this workspace only', async () => {
    const admin = await Client.login(email('example.test'), 'Recent Admin');
    const ws = (await admin.post('/api/workspaces', { name: 'Recent team' })).body.id as string;
    const token = (await admin.post(`/api/workspaces/${ws}/invites`, { role: 'editor' })).body.token as string;
    const editor = await Client.login(email('example.test'), 'Recent Editor');
    expect((await editor.post(`/api/invites/${token}/accept`)).status).toBe(200);

    const p = await lockedProcedure(admin, 'Recent igniter');
    expect((await admin.post(`/api/procedures/${p.procedureId}/move`, { workspace_id: ws })).status).toBe(200);
    await tick();
    const other = (await admin.post('/api/procedures', { title: 'Recent other', workspace_id: ws })).body.id as string;
    await tick();
    const { runId, res } = await startRun(admin, device(), p, { name: 'First' });
    expect(res.status, JSON.stringify(res.body)).toBe(201);

    await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: [{ id: 'e', parent_id: null, code: 'E', name: 'Electrical' }, { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' }] });
    const part = (await admin.post(inv(ws, 'parts'), { kind: 'catalogue', name: 'Recent buck', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body.part;
    await tick();
    const item = (await admin.post(inv(ws, 'stock'), { part_id: part.id, qty: '1', location_id: 'root' })).body.items[0];

    const mine = await admin.get(`/api/workspaces/${ws}/recent`);
    expect(mine.status).toBe(200);
    expect(mine.body.procedures.map((x: { id: string }) => x.id)).toEqual([other, p.procedureId]);
    expect(mine.body.runs.map((x: { id: string }) => x.id)).toEqual([runId]);
    expect(mine.body.runs[0]).toMatchObject({ procedure_title: 'Recent igniter', letter: 'A', name: 'First', state: 'open' });
    // PROC-04, RUN-03b: procedures and runs carry their numbers, as parts and stock do (P00001A, P00001A RN1).
    expect(mine.body.procedures.every((x: { code: string; letter: string }) => /^P\d{5}$/.test(x.code) && x.letter === 'A')).toBe(true);
    expect(mine.body.runs[0].procedure_code).toMatch(/^P\d{5}$/);
    expect(mine.body.opened).toEqual([]);

    // Opening a procedure is recorded on the server, so every device lists it.
    expect((await admin.post(`/api/procedures/${p.procedureId}/viewed`)).status).toBe(200);
    await tick();
    expect((await editor.post(`/api/procedures/${other}/viewed`)).status).toBe(200);
    const opened = (await admin.get(`/api/workspaces/${ws}/recent`)).body.opened;
    expect(opened.map((x: { id: string; title: string }) => [x.id, x.title])).toEqual([[p.procedureId, 'Recent igniter']]);
    expect(opened[0].code).toMatch(/^P\d{5}$/);
    expect((await editor.get(`/api/workspaces/${ws}/recent`)).body.opened.map((x: { id: string }) => x.id)).toEqual([other]);
    const stuff = (await admin.get(inv(ws, 'recent'))).body as { kind: string; ms: number; part?: { id: string }; view?: { item: { id: string } } }[];
    expect(stuff.map((x) => [x.kind, x.part?.id ?? x.view?.item.id])).toEqual([
      ['item', item.id],
      ['part', part.id],
    ]);
    expect(stuff[0]!.ms).toBeGreaterThanOrEqual(stuff[1]!.ms);
    // An obsolete part isn't something to go back to: it leaves the list (its stock doesn't).
    expect((await admin.post(inv(ws, `parts/${part.id}/obsolete`), { value: true })).status).toBe(200);
    expect(((await admin.get(inv(ws, 'recent'))).body as typeof stuff).map((x) => [x.kind, x.part?.id ?? x.view?.item.id])).toEqual([['item', item.id]]);

    // Someone else's edits aren't mine; once they edit, theirs show for them only.
    expect((await editor.get(`/api/workspaces/${ws}/recent`)).body).toMatchObject({ procedures: [], runs: [] });
    expect((await editor.get(inv(ws, 'recent'))).body).toEqual([]);
    expect((await editor.patch(`/api/procedures/${other}`, { description: 'Mine now' })).status).toBe(200);
    expect((await editor.get(`/api/workspaces/${ws}/recent`)).body.procedures.map((x: { id: string }) => x.id)).toEqual([other]);

    // Not a member: no access.
    const stranger = await Client.login(email('example.test'), 'Stranger');
    expect([403, 404]).toContain((await stranger.get(`/api/workspaces/${ws}/recent`)).status);
    expect([403, 404]).toContain((await stranger.get(inv(ws, 'recent'))).status);
    expect([403, 404]).toContain((await stranger.post(`/api/procedures/${p.procedureId}/viewed`)).status);
  });
});
