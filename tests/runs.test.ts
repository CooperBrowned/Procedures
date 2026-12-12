import { beforeAll, describe, expect, it } from 'vitest';
import { uuidv7 } from '../web/src/lib/ids';
import { Client, email, socketFactory, sql, until, WS_BASE } from './client';
import { device, lockedProcedure, startRun, submit, type Locked } from './fixtures';

let owner: Client;
let p: Locked;

beforeAll(async () => {
  owner = await Client.login(email('umd.edu'), 'Run Owner');
  p = await lockedProcedure(owner);
});

const state = async (c: Client, runId: string) => (await c.get(`/api/runs/${runId}`)).body.run;

describe('run lifecycle', () => {
  it('RUN-01 a run starts only from a locked revision', async () => {
    const draftOnly = (await owner.post('/api/procedures', { title: 'Draft only' })).body.id;
    const revA = (await owner.get(`/api/procedures/${draftOnly}`)).body.revisions[0].id;
    const dev = device();
    const { res } = await startRun(owner, dev, { ...p, revisionId: revA });
    expect(res.status).toBe(409);
  });

  it('RUN-02/03 a run records its revision and hash and renders that content', async () => {
    const dev = device();
    const { runId, res } = await startRun(owner, dev, p, { name: 'First run' });
    expect(res.status, JSON.stringify(res.body)).toBe(201);
    const run = await state(owner, runId);
    expect(run.content_hash).toBe(p.hash);
    expect(run.revision_id).toBe(p.revisionId);
    expect(run.state.name).toBe('First run');
    expect(run.content.steps).toHaveLength(3);
    expect(run.progress).toEqual({ total: 4, completed: 0, skipped: 0 });
  });

  it('RUN-06/07/11/13/16 execute a run end to end', async () => {
    const dev = device();
    const { runId } = await startRun(owner, dev, p);

    // RUN-11: required verification blocks completion.
    let r = await submit(owner, dev, runId, { type: 'node.completed', payload: { node_id: p.s2 } });
    expect(r.results[0]).toMatchObject({ status: 'rejected' });

    r = await submit(
      owner,
      dev,
      runId,
      { type: 'verify.checkbox_set', payload: { node_id: p.s2, verification_id: p.chk, checked: true } },
      { type: 'node.completed', payload: { node_id: p.s2 } },
      // RUN-16: out of range is flagged but doesn't block.
      { type: 'verify.number_set', payload: { node_id: p.s1, verification_id: p.num, value: '3.10' } },
      { type: 'verify.text_committed', payload: { node_id: p.s1a, verification_id: p.txt, text: 'LOT-42' } },
      { type: 'node.completed', payload: { node_id: p.s1a } },
      { type: 'node.completed', payload: { node_id: p.s1 } },
      // RUN-13: skip with a reason. The photo step's verification is optional anyway.
      { type: 'node.skipped', payload: { node_id: p.s3, reason: 'Camera broke' } },
    );
    expect(r.results.map((x) => x.status)).toEqual(Array(7).fill('accepted'));
    let run = await state(owner, runId);
    expect(run.progress).toEqual({ total: 4, completed: 3, skipped: 1 });
    expect(run.issues.map((i: { kind: string }) => i.kind).sort()).toEqual(['out_of_range', 'skipped']);
    expect(run.remaining).toEqual([]);

    r = await submit(owner, dev, runId, { type: 'run.completed', payload: {} });
    expect(r.results[0]!.status).toBe('accepted');
    run = await state(owner, runId);
    expect(run.state.completion).not.toBeNull();

    // RUN-07: inputs after completion don't change the run; comments still work.
    r = await submit(
      owner,
      dev,
      runId,
      { type: 'node.undone', payload: { node_id: p.s2 } },
      { type: 'comment.added', payload: { node_id: p.s2, comment_id: uuidv7(), text: 'All good', images: [] } },
    );
    run = await state(owner, runId);
    expect(run.state.nodes[p.s2].status).toBe('completed');
    expect(run.state.post_completion).toContain(r.events[0]!.id);
    expect(Object.values(run.state.comments).map((c) => (c as { versions: string[] }).versions[0])).toEqual(['All good']);

    // The list index follows the run (RUN-08).
    const list = (await owner.get(`/api/procedures/${p.procedureId}/runs?state=completed`)).body;
    expect(list.find((x: { id: string }) => x.id === runId)).toMatchObject({ state: 'completed', issue_count: 2, progress_completed: 3 });
  });

  it('RUN-03a runs are numbered per procedure, never twice, and keep their number', async () => {
    const q = await lockedProcedure(owner, 'Numbered');
    const list = async () => ((await owner.get(`/api/procedures/${q.procedureId}/runs?show_inactive=1`)).body as { id: string; number: number }[]);
    const first = await startRun(owner, device(), q);
    expect(first.res.status).toBe(201);
    // Five at once: all different numbers.
    const many = await Promise.all([1, 2, 3, 4, 5].map(() => startRun(owner, device(), q)));
    expect(many.every((m) => m.res.status === 201)).toBe(true);
    const numbers = (await list()).map((r) => r.number).sort((a, b) => a - b);
    expect(numbers).toEqual([1, 2, 3, 4, 5, 6]);
    expect((await list()).find((r) => r.id === first.runId)?.number).toBe(1);

    // A retried create (lost response) keeps its number and adds none.
    const dev = device();
    const runId = uuidv7();
    const created = dev.make(runId, { type: 'run.created', payload: { revision_id: q.revisionId, content_hash: q.hash, name: '', deadline: null, assignees: [] } });
    expect((await owner.post('/api/runs', { event: created })).status).toBe(201);
    expect((await owner.post('/api/runs', { event: created })).status).toBeLessThan(300);
    const after = await list();
    expect(after).toHaveLength(7);
    expect(after.find((r) => r.id === runId)?.number).toBe(7);

    // An unnamed run is fine (the number is its name), and numbers can't be changed.
    expect((await owner.get(`/api/runs/${runId}`)).body.run.state.name).toBe('');
    expect(() => sql(`UPDATE runs SET number = 99 WHERE id = '${runId}'`)).toThrow();
  });

  it('SYNC-02 resubmitting the same events stores nothing twice', async () => {
    const dev = device();
    const { runId } = await startRun(owner, dev, p);
    const e = dev.make(runId, { type: 'verify.checkbox_set', payload: { node_id: p.s2, verification_id: p.chk, checked: true } });
    await owner.post(`/api/runs/${runId}/events`, { events: [e] });
    const again = await owner.post(`/api/runs/${runId}/events`, { events: [e] });
    expect(again.body.results[0].status).toBe('duplicate');
    expect((await owner.get(`/api/runs/${runId}/events`)).body.events).toHaveLength(2);
  });

  it('HIST-01..03 history lists every event with a verified hash chain', async () => {
    const dev = device();
    const { runId } = await startRun(owner, dev, p);
    await submit(owner, dev, runId, { type: 'verify.checkbox_set', payload: { node_id: p.s2, verification_id: p.chk, checked: true } });
    const h = (await owner.get(`/api/runs/${runId}/events`)).body;
    expect(h.chain.ok).toBe(true);
    expect(h.chain.head).toBe(h.events.at(-1).hash);
    expect(h.events[1]).toMatchObject({ type: 'verify.checkbox_set', tz: expect.any(String), device_id: dev.deviceId });
    // HIST-02: no way to edit or delete events.
    expect((await owner.del(`/api/runs/${runId}/events`)).status).toBe(404);
  });
});

describe('access and assignment', () => {
  it('SHR-08 / SYNC-03 events from someone without edit access are stored as rejected and audited', async () => {
    const viewerEmail = email('example.test');
    const viewer = await Client.login(viewerEmail);
    await owner.post(`/api/procedures/${p.procedureId}/shares`, { kind: 'email', email: viewerEmail, role: 'viewer' });
    const { runId } = await startRun(owner, device(), p);
    const r = await submit(viewer, device(), runId, { type: 'verify.checkbox_set', payload: { node_id: p.s2, verification_id: p.chk, checked: true } });
    expect(r.results[0]).toMatchObject({ status: 'rejected', reason: expect.stringMatching(/forbidden/) });
    expect((await state(owner, runId)).state.verifications[p.chk].checked).toBe(false);
    const audited = sql<{ c: number }>(`SELECT COUNT(*) AS c FROM audit_log WHERE action = 'sync.rejected' AND target_id = '${runId}'`);
    expect(audited[0]!.c).toBe(1);
  });

  it('runs of private procedures are invisible to others', async () => {
    const { runId } = await startRun(owner, device(), p);
    const stranger = await Client.login(email('example.test'));
    expect((await stranger.get(`/api/runs/${runId}`)).status).toBe(403);
    expect((await stranger.get(`/api/procedures/${p.procedureId}/runs`)).status).toBe(403);
  });

  it('RUN-04 assignees must be workspace members; Assigned to me lists the run', async () => {
    // RUN-04 (amended v0.3): the picker and the check use the procedure's workspace.
    const ws = (await owner.post('/api/workspaces', { name: 'Run crew' })).body.id as string;
    const colleagueEmail = email('umd.edu');
    const colleague = await Client.login(colleagueEmail, 'Colleague');
    const colleagueId = (await colleague.get('/api/me')).body.id;
    const outsiderId = (await (await Client.login(email('umd.edu'))).get('/api/me')).body.id;
    await owner.post(`/api/workspaces/${ws}/members`, { email: colleagueEmail, role: 'viewer' });
    expect((await owner.post(`/api/procedures/${p.procedureId}/move`, { folder_id: null, workspace_id: ws })).status).toBe(200);

    const picker = (await owner.get(`/api/workspaces/${ws}/people?q=Colleague`)).body;
    expect(picker.map((u: { id: string }) => u.id)).toEqual([colleagueId]);

    const bad = await startRun(owner, device(), p, { assignees: [outsiderId] });
    expect(bad.res.status).toBe(400);
    const { runId } = await startRun(owner, device(), p, { assignees: [colleagueId] });
    const mine = (await colleague.get('/api/assigned')).body;
    expect(mine.map((r: { id: string }) => r.id)).toContain(runId);

    const r = await submit(owner, device(), runId, { type: 'run.assigned', payload: { user_id: outsiderId } });
    expect(r.results[0]!.status).toBe('rejected');
  });
});

describe('real time (RUN-09, RT-04)', () => {
  function runSocket(c: Client, runId: string) {
    const ws = socketFactory(c)(`${WS_BASE}/api/runs/${runId}/ws`);
    const messages: { type: string; [k: string]: unknown }[] = [];
    ws.onmessage = (e) => messages.push(JSON.parse(e.data as string));
    return { ws, messages, opened: new Promise((r) => (ws.onopen = r)) };
  }

  it('another user sees a completion within a second; text leases are exclusive and typing is relayed', async () => {
    const editorEmail = email('example.test');
    const editor = await Client.login(editorEmail, 'Second Editor');
    await owner.post(`/api/procedures/${p.procedureId}/shares`, { kind: 'email', email: editorEmail, role: 'editor' });
    const { runId } = await startRun(owner, device(), p);
    const a = runSocket(owner, runId);
    const b = runSocket(editor, runId);
    await Promise.all([a.opened, b.opened]);
    await until(() => b.messages.some((m) => m.type === 'state'));

    const dev = device();
    const sentAt = Date.now();
    a.ws.send(JSON.stringify({ type: 'submit', events: [dev.make(runId, { type: 'verify.checkbox_set', payload: { node_id: p.s2, verification_id: p.chk, checked: true } })] }));
    await until(() => b.messages.some((m) => m.type === 'state' && (m.run as any).state.verifications[p.chk].checked), 2000, 'B sees the change');
    expect(Date.now() - sentAt).toBeLessThan(1000);

    a.ws.send(JSON.stringify({ type: 'lease', verification_id: p.txt }));
    await until(() => b.messages.some((m) => m.type === 'leases' && (m.leases as any[]).some((l) => l.verification_id === p.txt)), 2000, 'lease seen');
    b.ws.send(JSON.stringify({ type: 'lease', verification_id: p.txt }));
    await until(() => b.messages.some((m) => m.type === 'lease_denied'), 2000, 'lease denied');
    a.ws.send(JSON.stringify({ type: 'typing', verification_id: p.txt, text: 'LOT-4' }));
    await until(() => b.messages.some((m) => m.type === 'typing' && m.text === 'LOT-4'), 2000, 'typing relayed');
    a.ws.close();
    b.ws.close();
  });
});

describe('the Runs view and run search (check-on-the-teams-runs.md, UI-07)', () => {
  it('lists a workspace’s runs with filters, and search finds runs by serial or name', async () => {
    const me = await Client.login(email('umd.edu'), 'Runs Viewer');
    const proc = await lockedProcedure(me, 'Igniter check');
    const meId = (await me.get('/api/me')).body.id as string;
    const ws = (await me.get('/api/workspaces')).body.find((w: { personal: boolean }) => w.personal).id as string;
    const dev = device();
    const a = await startRun(me, dev, proc, { name: 'Night test', assignees: [meId] });
    const b = await startRun(me, dev, proc, { name: 'Bench' });
    expect(a.res.status).toBe(201);
    expect(b.res.status).toBe(201);

    const list = async (q = '') => (await me.get(`/api/workspaces/${ws}/runs${q}`)).body;
    const all = await list();
    expect(all.runs.map((r: { id: string }) => r.id).sort()).toEqual([a.runId, b.runId].sort());
    expect(all.assignees).toEqual([expect.objectContaining({ run_id: a.runId, user_id: meId, display_name: 'Runs Viewer' })]);
    expect((await list('?assignee=me')).runs.map((r: { id: string }) => r.id)).toEqual([a.runId]);
    expect((await list('?assignee=none')).runs.map((r: { id: string }) => r.id)).toEqual([b.runId]);
    expect((await list('?state=completed')).runs).toEqual([]);
    expect((await list('?overdue=1')).runs).toEqual([]);

    const stranger = await Client.login(email('umd.edu'));
    expect((await stranger.get(`/api/workspaces/${ws}/runs`)).status).toBe(403);

    const found = (await me.get(`/api/runs/search?q=${encodeURIComponent('Night')}`)).body;
    expect(found.map((r: { id: string }) => r.id)).toEqual([a.runId]);
    const bySerial = (await me.get(`/api/runs/search?q=${encodeURIComponent('Igniter check Rev A Run')}`)).body;
    expect(bySerial).toHaveLength(2);
    expect((await stranger.get(`/api/runs/search?q=${encodeURIComponent('Igniter')}`)).body).toEqual([]);
  });
});

describe('comments from past runs (editor)', () => {
  it('a new revision’s steps show what was said about them in earlier runs', async () => {
    const q = await lockedProcedure(owner, 'Commented');
    const dev = device();
    const { runId } = await startRun(owner, dev, q, { name: 'Bench' });
    const kept = uuidv7();
    const gone = uuidv7();
    const r = await submit(
      owner,
      dev,
      runId,
      { type: 'comment.added', payload: { node_id: q.s1, comment_id: kept, text: 'Meter reads high', images: [] } },
      { type: 'comment.edited', payload: { comment_id: kept, text: 'Meter reads 0.2 high' } },
      { type: 'comment.added', payload: { node_id: q.s2, comment_id: gone, text: 'oops', images: [] } },
      { type: 'comment.hidden', payload: { comment_id: gone } },
    );
    expect(r.results.map((x) => x.status)).toEqual(Array(4).fill('accepted'));

    // The next revision's draft keeps the step's id, so the comment finds it.
    const revB = (await owner.post(`/api/procedures/${q.procedureId}/revisions`)).body.id as string;
    await until(async () => (await owner.get(`/api/revisions/${revB}`)).body.content?.steps?.[0]?.id === q.s1, 5000, 'draft seeded');

    const get = async (c: Client) => c.get(`/api/procedures/${q.procedureId}/run-comments`);
    let res = await get(owner);
    expect(res.status).toBe(200);
    expect(res.body.incomplete).toBe(false);
    expect(res.body.comments).toHaveLength(1);
    const c = res.body.comments[0];
    expect(c).toMatchObject({ id: kept, run_id: runId, node_id: q.s1, text: 'Meter reads 0.2 high', edited: true, letter: 'A', run_number: 1, by_name: 'Run Owner', images: [] });
    expect(c.created_ms).toBeGreaterThan(0);

    // Runs from before the index are copied in the first time it's asked for.
    sql(`DELETE FROM run_comments WHERE run_id = '${runId}'`);
    sql(`UPDATE runs SET comments_indexed = 0 WHERE id = '${runId}'`);
    res = await get(owner);
    expect(res.body.comments).toEqual([c]);
    expect(sql<{ n: number }>(`SELECT comments_indexed AS n FROM runs WHERE id = '${runId}'`)[0]!.n).toBe(1);

    // Viewers read them; people without access don't.
    const viewerEmail = email('example.test');
    const viewer = await Client.login(viewerEmail);
    expect((await get(viewer)).status).not.toBe(200);
    await owner.post(`/api/procedures/${q.procedureId}/shares`, { kind: 'email', email: viewerEmail, role: 'viewer' });
    expect((await get(viewer)).body.comments).toHaveLength(1);
  });
});
