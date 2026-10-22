import { beforeAll, describe, expect, it } from 'vitest';
import { uuidv7 } from '../web/src/lib/ids';
import { Client, email } from './client';
import { device, lockedProcedure, type Locked } from './fixtures';

let owner: Client;
let p: Locked;

beforeAll(async () => {
  owner = await Client.login(email('umd.edu'), 'Offline Owner');
  p = await lockedProcedure(owner, 'Offline procedure');
});

describe('offline sync (M7)', () => {
  it('OFF-02c the manifest lists the latest locked revision of every accessible procedure', async () => {
    const m = (await owner.get('/api/offline/manifest')).body as { procedure_id: string; revision_id: string; content_hash: string; letter: string }[];
    expect(m.find((x) => x.procedure_id === p.procedureId)).toMatchObject({ revision_id: p.revisionId, content_hash: p.hash, letter: 'A' });
    // Someone else's private procedure isn't in theirs.
    const stranger = await Client.login(email('example.org', 'stranger'), 'Stranger');
    const theirs = (await stranger.get('/api/offline/manifest')).body as { procedure_id: string }[];
    expect(theirs.some((x) => x.procedure_id === p.procedureId)).toBe(false);
  });

  it('OFF-03/04 SYNC-01/02 a run started and finished offline syncs in order, and resending is harmless', async () => {
    const dev = device();
    const runId = uuidv7();
    // Everything below was made with no connection, in this order, then sent as the outbox does.
    const created = dev.make(runId, {
      type: 'run.created',
      payload: { revision_id: p.revisionId, content_hash: p.hash, name: 'Done offline', deadline: null, assignees: [] },
    });
    const later = [
      dev.make(runId, { type: 'verify.text_committed', payload: { node_id: p.s1a, verification_id: p.txt, text: 'LOT-7' } }),
      dev.make(runId, { type: 'node.completed', payload: { node_id: p.s1a } }),
      dev.make(runId, { type: 'verify.number_set', payload: { node_id: p.s1, verification_id: p.num, value: '2.0' } }),
      dev.make(runId, { type: 'node.completed', payload: { node_id: p.s1 } }),
      dev.make(runId, { type: 'verify.checkbox_set', payload: { node_id: p.s2, verification_id: p.chk, checked: true } }),
      dev.make(runId, { type: 'node.completed', payload: { node_id: p.s2 } }),
      dev.make(runId, { type: 'node.skipped', payload: { node_id: p.s3, reason: 'No camera' } }),
      dev.make(runId, { type: 'run.completed', payload: {} }),
    ];

    expect((await owner.post('/api/runs', { event: created })).status).toBe(201);
    // The answer to run creation was lost: the outbox sends it again.
    expect((await owner.post('/api/runs', { event: created })).status).toBeLessThan(300);

    const first = await owner.post(`/api/runs/${runId}/events`, { events: later.slice(0, 5), connect_wall_ms: Date.now() });
    expect(first.body.results.map((r: { status: string }) => r.status)).toEqual(Array(5).fill('accepted'));
    // Connection dropped before the ack: the whole outbox goes again, duplicates included.
    const second = await owner.post(`/api/runs/${runId}/events`, { events: later, connect_wall_ms: Date.now() });
    expect(second.body.results.map((r: { status: string }) => r.status)).toEqual([...Array(5).fill('duplicate'), 'accepted', 'accepted', 'accepted']);

    const run = (await owner.get(`/api/runs/${runId}`)).body.run;
    expect(run.state.completion).toBeTruthy();
    expect(run.progress).toEqual({ total: 4, completed: 3, skipped: 1 });
    const history = (await owner.get(`/api/runs/${runId}/events`)).body;
    expect(history.events).toHaveLength(1 + later.length);
    expect(history.chain.ok).toBe(true);
  });

  it('SYNC-06 a device whose clock is far off is flagged, but its events are kept', async () => {
    const dev = device();
    const runId = uuidv7();
    const created = dev.make(runId, {
      type: 'run.created',
      payload: { revision_id: p.revisionId, content_hash: p.hash, name: 'Skewed', deadline: null, assignees: [] },
    });
    expect((await owner.post('/api/runs', { event: created })).status).toBe(201);
    const e = dev.make(runId, { type: 'verify.checkbox_set', payload: { node_id: p.s2, verification_id: p.chk, checked: true } });
    const res = await owner.post(`/api/runs/${runId}/events`, { events: [e], connect_wall_ms: Date.now() + 60 * 60 * 1000 });
    expect(res.body.results[0].status).toBe('accepted');
    const history = (await owner.get(`/api/runs/${runId}/events`)).body;
    const stored = history.events.find((x: { id: string }) => x.id === e.id);
    expect(JSON.stringify([stored, history.labels?.[e.id]])).toContain('clock_skew');
  });
});
