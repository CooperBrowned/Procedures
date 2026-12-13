import * as Y from 'yjs';
import { describe, expect, it } from 'vitest';
import { DraftConnection } from '../web/src/lib/editor/connection';
import { addNode } from '../web/src/lib/editor/doc';
import { uuidv7 } from '../web/src/lib/ids';
import { Client, email, socketFactory, until, WS_BASE } from './client';
import { device, lockedProcedure, startRun, submit } from './fixtures';

// UI-08: the procedure and run lists sort in the order asked for, and by default put what the
// caller edited (or worked on) most recently first.

const tick = () => new Promise((r) => setTimeout(r, 5));

async function team(): Promise<{ admin: Client; editor: Client; ws: string }> {
  const admin = await Client.login(email('example.test'), 'Sort Admin');
  const ws = (await admin.post('/api/workspaces', { name: 'Sorting team' })).body.id as string;
  const token = (await admin.post(`/api/workspaces/${ws}/invites`, { role: 'editor' })).body.token as string;
  const editor = await Client.login(email('example.test'), 'Sort Editor');
  expect((await editor.post(`/api/invites/${token}/accept`)).status).toBe(200);
  return { admin, editor, ws };
}

describe('UI-08 sorting', () => {
  it('procedure lists sort by my edits, anyone’s, age or name; draft editing counts', async () => {
    const { admin, editor, ws } = await team();
    const ids: Record<string, string> = {};
    for (const title of ['Alpha', 'test 9', 'Test 10']) {
      const res = await admin.post('/api/procedures', { title, workspace_id: ws });
      expect(res.status, JSON.stringify(res.body)).toBe(201);
      ids[title] = res.body.id;
      await tick();
    }
    for (const name of ['Box 10', 'box 9']) {
      expect((await admin.post('/api/folders', { name, workspace_id: ws })).status).toBe(201);
    }
    await tick();
    expect((await editor.patch(`/api/procedures/${ids['test 9']}`, { description: 'Edited by the editor' })).status).toBe(200);

    const list = async (c: Client, sort = '') => {
      const body = (await c.get(`/api/workspaces/${ws}${sort ? `?sort=${sort}` : ''}`)).body;
      return { folders: body.folders.map((f: { name: string }) => f.name), procedures: body.procedures.map((p: { name: string }) => p.name) };
    };
    expect(await list(admin)).toEqual({ folders: ['box 9', 'Box 10'], procedures: ['Test 10', 'test 9', 'Alpha'] });
    expect((await list(editor)).procedures).toEqual(['test 9', 'Test 10', 'Alpha']);
    expect((await list(admin, 'mine')).procedures).toEqual(['Test 10', 'test 9', 'Alpha']);
    expect((await list(admin, 'edited')).procedures).toEqual(['test 9', 'Test 10', 'Alpha']);
    expect((await list(admin, 'new')).procedures).toEqual(['Test 10', 'test 9', 'Alpha']);
    expect((await list(admin, 'old')).procedures).toEqual(['Alpha', 'test 9', 'Test 10']);
    expect((await list(admin, 'name')).procedures).toEqual(['Alpha', 'test 9', 'Test 10']);
    expect(await list(admin, 'name-desc')).toEqual({ folders: ['Box 10', 'box 9'], procedures: ['Test 10', 'test 9', 'Alpha'] });
    // An unknown order is the default, never SQL.
    expect((await list(admin, encodeURIComponent('title; DROP TABLE procedures'))).procedures).toEqual(['Test 10', 'test 9', 'Alpha']);

    // Editing a draft in the editor counts as editing the procedure.
    const rev = (await editor.get(`/api/procedures/${ids['Alpha']}`)).body.revisions[0].id as string;
    const conn = new DraftConnection(`${WS_BASE}/api/revisions/${rev}/ws`, new Y.Doc(), socketFactory(editor));
    try {
      await until(() => conn.editable, 5000, 'editable');
      addNode(conn.doc, null);
      await until(async () => (await list(editor)).procedures[0] === 'Alpha', 5000, 'Alpha first for the editor');
    } finally {
      conn.destroy();
    }
    expect((await list(admin)).procedures).toEqual(['Test 10', 'test 9', 'Alpha']);
    expect((await list(admin, 'edited')).procedures[0]).toBe('Alpha');

    // Inside a folder too.
    const folder = (await admin.get(`/api/workspaces/${ws}`)).body.folders[0].id as string;
    for (const title of ['Step 2', 'Step 10']) expect((await admin.post('/api/procedures', { title, folder_id: folder })).status).toBe(201);
    const inFolder = async (sort: string) => (await admin.get(`/api/folders/${folder}?sort=${sort}`)).body.procedures.map((p: { name: string }) => p.name);
    expect(await inFolder('name')).toEqual(['Step 2', 'Step 10']);
    expect(await inFolder('mine')).toEqual(['Step 10', 'Step 2']);
  });

  it('run lists sort by what I worked on, anyone’s changes, deadline, age or serial', async () => {
    const { admin, editor, ws } = await team();
    const p = await lockedProcedure(admin, 'Igniter sort');
    expect((await admin.post(`/api/procedures/${p.procedureId}/move`, { folder_id: null, workspace_id: ws })).status).toBe(200);
    const dev = device();
    const runs: string[] = [];
    for (const name of ['First', 'Second', 'Third']) {
      const { runId, res } = await startRun(admin, dev, p, { name });
      expect(res.status, JSON.stringify(res.body)).toBe(201);
      runs.push(runId);
      await tick();
    }
    const [r1, r2, r3] = runs as [string, string, string];
    const r = await submit(editor, device(), r1, { type: 'comment.added', payload: { node_id: p.s2, comment_id: uuidv7(), text: 'Looks fine', images: [] } });
    expect(r.results[0]!.status).toBe('accepted');

    const inWs = async (c: Client, sort = '') => (await c.get(`/api/workspaces/${ws}/runs${sort ? `?sort=${sort}` : ''}`)).body.runs.map((x: { id: string }) => x.id);
    expect(await inWs(admin)).toEqual([r3, r2, r1]);
    expect(await inWs(editor)).toEqual([r1, r3, r2]);
    expect(await inWs(admin, 'edited')).toEqual([r1, r3, r2]);
    expect(await inWs(admin, 'deadline')).toEqual([r3, r2, r1]);
    expect(await inWs(admin, 'new')).toEqual([r3, r2, r1]);
    expect(await inWs(admin, 'old')).toEqual([r1, r2, r3]);
    expect(await inWs(admin, 'serial')).toEqual([r1, r2, r3]);

    const ofProc = async (c: Client, sort = '') => (await c.get(`/api/procedures/${p.procedureId}/runs${sort ? `?sort=${sort}` : ''}`)).body.map((x: { id: string }) => x.id);
    expect(await ofProc(editor)).toEqual([r1, r3, r2]);
    expect(await ofProc(admin)).toEqual([r3, r2, r1]);
    expect(await ofProc(admin, 'serial')).toEqual([r1, r2, r3]);
  });
});
