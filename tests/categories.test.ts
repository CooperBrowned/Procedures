import { describe, expect, it } from 'vitest';
import { Client, email, sql } from './client';
import { device, lockedProcedure, startRun } from './fixtures';

// PROC-03, RUN-24 (v0.3): procedures and runs can be filed under their workspace's categories
// (the current year's tree, the same one parts use), in place of folders. Filing is optional.

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

/** Launch vehicle (L) › Avionics (AV), Recovery (RC); Ground (G). */
const CATEGORIES = [
  { id: 'c-l', parent_id: null, code: 'L', name: 'Launch vehicle' },
  { id: 'c-av', parent_id: 'c-l', code: 'AV', name: 'Avionics' },
  { id: 'c-rc', parent_id: 'c-l', code: 'RC', name: 'Recovery' },
  { id: 'c-g', parent_id: null, code: 'G', name: 'Ground' },
];

async function team() {
  const admin = await Client.login(email('umd.edu'), 'Filing Admin');
  const ws = (await admin.post('/api/workspaces', { name: 'Filing team' })).body.id as string;
  expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: CATEGORIES })).status).toBe(200);
  const viewerEmail = email('umd.edu');
  await admin.post(`/api/workspaces/${ws}/members`, { email: viewerEmail, role: 'viewer' });
  const viewer = await Client.login(viewerEmail);
  return { admin, viewer, ws };
}

const names = (items: { name: string }[]) => items.map((i) => i.name).sort();

describe('filing procedures (PROC-03)', () => {
  it('files on create and later, browses and searches by category, and keeps the tree from losing it', async () => {
    const { admin, viewer, ws } = await team();
    const make = async (title: string, category_id?: string) => {
      const res = await admin.post('/api/procedures', { title, workspace_id: ws, category_id });
      expect(res.status, JSON.stringify(res.body)).toBe(201);
      return res.body.id as string;
    };
    const arm = await make('Arm altimeter', 'c-av');
    const pack = await make('Pack chute', 'c-rc');
    const pad = await make('Pad checklist', 'c-g');
    const loose = await make('Loose notes');
    // Only categories of this workspace's current tree.
    expect((await admin.post('/api/procedures', { title: 'x', workspace_id: ws, category_id: 'nope' })).status).toBe(400);

    const list = async (query: string) => (await admin.get(`/api/workspaces/${ws}${query}`)).body;
    const all = await list('');
    expect(all.counts).toEqual({ 'c-av': 1, 'c-rc': 1, 'c-g': 1, '': 1 });
    expect(all.procedures.find((p: any) => p.id === arm).category_id).toBe('c-av');
    // A category and everything under it (the client sends the ids), or nothing filed.
    expect(names((await list('?category=c-l,c-av,c-rc')).procedures)).toEqual(['Arm altimeter', 'Pack chute']);
    expect(names((await list('?category=none')).procedures)).toEqual(['Loose notes']);
    // UI-07: search within the workspace, with or without a category.
    expect(names((await list('?q=PACK')).procedures)).toEqual(['Pack chute']);
    expect(names((await list('?q=a&category=c-g')).procedures)).toEqual(['Pad checklist']);
    expect((await list('?q=%25')).procedures).toEqual([]);

    // Filing later: editors only; "" takes it out; recorded in its activity.
    expect((await viewer.patch(`/api/procedures/${loose}`, { category_id: 'c-g' })).status).toBe(403);
    expect((await admin.patch(`/api/procedures/${loose}`, { category_id: 'c-g' })).status).toBe(200);
    expect((await admin.get(`/api/procedures/${loose}`)).body.category_id).toBe('c-g');
    expect((await admin.patch(`/api/procedures/${loose}`, { category_id: 'c-zz' })).status).toBe(400);
    expect((await admin.patch(`/api/procedures/${pad}`, { category_id: '' })).status).toBe(200);
    expect((await admin.get(`/api/procedures/${pad}`)).body.category_id).toBeNull();
    const activity = (await admin.get(`/api/procedures/${loose}/activity`)).body.map((a: any) => a.action);
    expect(activity).toContain('procedure.filed');

    // A category something is filed under stays (IPN-06); an empty one can go.
    const without = (id: string) => CATEGORIES.filter((c) => c.id !== id);
    const refused = await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: without('c-rc') });
    expect(refused.status).toBe(400);
    expect(refused.body.error).toMatch(/Recovery has parts, pieces, procedures or runs filed in it/);
    expect((await admin.patch(`/api/procedures/${pack}`, { category_id: '' })).status).toBe(200);
    expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: without('c-rc') })).status).toBe(200);
  });
});

describe('filing runs (RUN-24)', () => {
  it('a run starts in its procedure’s category, can be filed apart from it, and is found by category and serial', async () => {
    const { admin, viewer, ws } = await team();
    const p = await lockedProcedure(admin, 'Ignition test');
    expect((await admin.post(`/api/procedures/${p.procedureId}/move`, { workspace_id: ws })).status).toBe(200);
    expect((await admin.patch(`/api/procedures/${p.procedureId}`, { category_id: 'c-av' })).status).toBe(200);
    const dev = device();
    const first = (await startRun(admin, dev, p, { name: 'Bench' })).runId;
    const second = (await startRun(admin, dev, p, { name: 'Pad' })).runId;
    expect((await admin.get(`/api/runs/${first}`)).body.summary.category_id).toBe('c-av');

    expect((await viewer.patch(`/api/runs/${second}`, { category_id: 'c-g' })).status).toBe(403);
    expect((await admin.patch(`/api/runs/${second}`, { category_id: 'c-zz' })).status).toBe(400);
    expect((await admin.patch(`/api/runs/${second}`, { category_id: 'c-g' })).status).toBe(200);
    expect(sql<{ action: string }>(`SELECT action FROM audit_log WHERE target_id = '${second}'`).map((a) => a.action)).toContain('run.filed');

    const runs = async (query: string) => (await admin.get(`/api/workspaces/${ws}/runs?state=all${query}`)).body.runs.map((r: any) => r.id).sort();
    expect(await runs('&category=c-l,c-av,c-rc')).toEqual([first]);
    expect(await runs('&category=c-g')).toEqual([second]);
    expect(await runs('&category=none')).toEqual([]);
    expect(await runs('&q=ignition%20test%20rev%20a%20run%202')).toEqual([second]);
    expect(await runs('&q=bench')).toEqual([first]);

    // The run keeps the tree from losing its category too.
    expect((await admin.patch(`/api/procedures/${p.procedureId}`, { category_id: '' })).status).toBe(200);
    const refused = await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: CATEGORIES.filter((c) => c.id !== 'c-g') });
    expect(refused.status).toBe(400);

    // IPN-07: a new year's tree has new ids; procedures and runs follow their categories.
    expect((await admin.patch(`/api/procedures/${p.procedureId}`, { category_id: 'c-rc' })).status).toBe(200);
    const year = (await admin.get(inv(ws, 'settings'))).body.year as number;
    expect((await admin.post(inv(ws, 'year'), { year: year + 1 })).status).toBe(200);
    const fresh = (await admin.get(inv(ws, 'tree'))).body.tree.categories as { id: string; code: string }[];
    const id = (code: string) => fresh.find((c) => c.code === code)!.id;
    expect((await admin.get(`/api/procedures/${p.procedureId}`)).body.category_id).toBe(id('RC'));
    expect(await runs(`&category=${id('AV')}`)).toEqual([first]);
    expect(await runs(`&category=${id('G')}`)).toEqual([second]);

    // WS-10: categories are a workspace's own, so a move leaves the procedure and its runs unfiled.
    const other = (await admin.post('/api/workspaces', { name: 'Elsewhere' })).body.id as string;
    expect((await admin.post(`/api/procedures/${p.procedureId}/move`, { workspace_id: other })).status).toBe(200);
    expect((await admin.get(`/api/procedures/${p.procedureId}`)).body.category_id).toBeNull();
    expect((await admin.get(`/api/workspaces/${other}/runs?state=all&category=none`)).body.runs).toHaveLength(2);
  });
});
