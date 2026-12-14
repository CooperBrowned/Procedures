import { afterEach, describe, expect, it } from 'vitest';
import * as Y from 'yjs';
import { addNode, addVerification, nodesOf, setVerificationField } from '../web/src/lib/editor/doc';
import { DraftConnection } from '../web/src/lib/editor/connection';
import { Client, email, socketFactory, until, WS_BASE } from './client';

const open: DraftConnection[] = [];
afterEach(() => {
  open.splice(0).forEach((c) => c.destroy());
});

function connect(c: Client, revisionId: string): DraftConnection {
  const conn = new DraftConnection(`${WS_BASE}/api/revisions/${revisionId}/ws`, new Y.Doc(), socketFactory(c));
  open.push(conn);
  return conn;
}

async function newProcedure(c: Client, title: string) {
  const id = (await c.post('/api/procedures', { title })).body.id as string;
  const p = (await c.get(`/api/procedures/${id}`)).body;
  return { id, revA: p.revisions[0].id as string };
}

const setText = (doc: Y.Doc, node: string, field: string, text: string) => {
  const t = nodesOf(doc).get(node)!.get(field) as Y.Text;
  doc.transact(() => {
    t.delete(0, t.length);
    t.insert(0, text);
  });
};

/** Write a small two-step procedure into a draft and wait until the server has it. */
async function author(c: Client, conn: DraftConnection, revisionId: string) {
  await until(() => conn.editable, 5000, 'editable');
  const doc = conn.doc;
  const s1 = addNode(doc, null);
  setText(doc, s1, 'title', 'Inspect e-match');
  setText(doc, s1, 'instructions', 'Use the **200 Ω** range.');
  const num = addVerification(doc, s1, 'number')!;
  setVerificationField(doc, s1, num, 'label', 'Resistance');
  setVerificationField(doc, s1, num, 'min', '1.0');
  setVerificationField(doc, s1, num, 'max', '2.5');
  const s1a = addNode(doc, s1);
  setText(doc, s1a, 'title', 'Record lot');
  const txt = addVerification(doc, s1a, 'text')!;
  setVerificationField(doc, s1a, txt, 'label', 'Lot number');
  const s2 = addNode(doc, null);
  setText(doc, s2, 'title', 'Load powder');
  const chk = addVerification(doc, s2, 'checkbox')!;
  setVerificationField(doc, s2, chk, 'label', 'Weighed');
  await until(async () => (await c.get(`/api/revisions/${revisionId}`)).body.content.steps.length === 2, 5000, 'server content');
  return { s1, s1a, s2, num, txt, chk };
}

describe('collaborative drafts', () => {
  it('EDIT-13/14 two editors see each other’s typing and concurrent edits merge', async () => {
    const owner = await Client.login(email('example.test'));
    const editorEmail = email('example.test');
    const editor = await Client.login(editorEmail);
    const { id, revA } = await newProcedure(owner, 'Collab');
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: editorEmail, role: 'editor' });

    const a = connect(owner, revA);
    const b = connect(editor, revA);
    await until(() => a.editable && b.editable, 5000, 'both editable');
    const node = addNode(a.doc, null);
    setText(a.doc, node, 'title', 'Hello');
    const seenAt = Date.now();
    await until(() => (nodesOf(b.doc).get(node)?.get('title') as Y.Text | undefined)?.toString() === 'Hello', 2000, 'B sees A');
    expect(Date.now() - seenAt).toBeLessThan(1000); // NFR-01

    // Both type into the same title at once.
    (nodesOf(a.doc).get(node)!.get('title') as Y.Text).insert(0, 'A:');
    (nodesOf(b.doc).get(node)!.get('title') as Y.Text).insert(5, '!');
    await until(
      () => (nodesOf(a.doc).get(node)!.get('title') as Y.Text).toString() === (nodesOf(b.doc).get(node)!.get('title') as Y.Text).toString(),
      2000,
      'converge',
    );
    expect((nodesOf(a.doc).get(node)!.get('title') as Y.Text).toString()).toBe('A:Hello!');
  });

  it('EDIT-13 typing is batched, and a long session is folded with nothing lost', async () => {
    const owner = await Client.login(email('example.test'));
    const { revA } = await newProcedure(owner, 'Long session');
    // One message per keystroke here (no batching), past the 300 stored updates that trigger folding.
    const a = new DraftConnection(`${WS_BASE}/api/revisions/${revA}/ws`, new Y.Doc(), socketFactory(owner), 0);
    open.push(a);
    await until(() => a.editable, 5000, 'editable');
    const node = addNode(a.doc, null);
    const title = () => nodesOf(a.doc).get(node)!.get('title') as Y.Text;
    const typed = 'Torque the motor retainer to spec. '.repeat(10);
    for (const ch of typed) {
      title().insert(title().length, ch);
      await new Promise((r) => setTimeout(r, 1));
    }
    let last = '';
    await until(async () => (last = (await owner.get(`/api/revisions/${revA}`)).body.content.steps[0]?.title ?? '') === typed, 10_000, 'server has it all').catch((e) => {
      throw new Error(`${e.message}: server has ${last.length} chars: …${last.slice(-40)}`);
    });
    // A fresh editor loads the folded document.
    const b = connect(owner, revA);
    await until(() => (nodesOf(b.doc).get(node)?.get('title') as Y.Text | undefined)?.toString() === typed, 5000, 'reloaded');
    // Batched (the default): a burst of typing arrives whole.
    (nodesOf(b.doc).get(node)!.get('title') as Y.Text).insert(0, 'Step: ');
    await until(() => title().toString() === `Step: ${typed}`, 2000, 'batched edit seen');
  });

  it('EDIT-15 presence lists who is editing which node', async () => {
    const owner = await Client.login(email('example.test'), 'Pat Presence');
    const { revA } = await newProcedure(owner, 'Presence');
    const a = connect(owner, revA);
    const b = connect(owner, revA);
    await until(() => a.editable && b.editable);
    a.setPresence('node-x');
    await until(() => b.state.peers.some((p) => p.node === 'node-x' && p.name === 'Pat Presence'), 2000, 'presence');
  });

  it('viewers can watch a draft but their edits are refused', async () => {
    const owner = await Client.login(email('example.test'));
    const viewerEmail = email('example.test');
    const viewer = await Client.login(viewerEmail);
    const { id, revA } = await newProcedure(owner, 'Watch only');
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: viewerEmail, role: 'viewer' });
    const v = connect(viewer, revA);
    await until(() => v.state.status === 'online' && v.state.synced);
    expect(v.editable).toBe(false);
    addNode(v.doc, null);
    await until(() => v.state.error !== null, 2000, 'refusal');
    expect((await owner.get(`/api/revisions/${revA}`)).body.content.steps).toEqual([]);
  });

  it('SEC-05 a cross-origin socket is refused', async () => {
    const owner = await Client.login(email('example.test'));
    const { revA } = await newProcedure(owner, 'Origin');
    const ws = new (WebSocket as unknown as new (u: string, i: object) => WebSocket)(`${WS_BASE}/api/revisions/${revA}/ws`, {
      headers: { Cookie: owner.cookie, Origin: 'https://evil.example' },
    });
    const outcome = await new Promise<string>((resolve) => {
      ws.onmessage = () => resolve('message');
      ws.onerror = () => resolve('refused');
      ws.onclose = () => resolve('refused');
    });
    expect(outcome).toBe('refused');
  });
});

describe('locking and revisions', () => {
  it('REV-04..06 lock freezes content with a hash; further edits are refused', async () => {
    const owner = await Client.login(email('example.test'));
    const { id, revA } = await newProcedure(owner, 'Lockable');
    const conn = connect(owner, revA);
    await author(owner, conn, revA);

    const res = await owner.post(`/api/revisions/${revA}/lock`);
    expect(res.status, JSON.stringify(res.body)).toBe(200);
    expect(res.body.hash).toMatch(/^sha256:[0-9a-f]{64}$/);
    await until(() => conn.state.status === 'locked', 2000, 'locked notice');

    const rev = (await owner.get(`/api/revisions/${revA}`)).body;
    expect(rev.state).toBe('locked');
    expect(rev.content_hash).toBe(res.body.hash);
    expect(rev.content.steps.map((s: { title: string }) => s.title)).toEqual(['Inspect e-match', 'Load powder']);
    expect(rev.content.steps[0].children[0].title).toBe('Record lot');
    expect(rev.content.steps[0].verifications[0].kind).toMatchObject({ type: 'number', min: '1.0', max: '2.5' });

    // REV-05: no more edits by any path.
    expect((await owner.post(`/api/revisions/${revA}/lock`)).status).toBe(409);
    const late = connect(owner, revA);
    await new Promise((r) => setTimeout(r, 1500));
    expect(late.state.synced).toBe(false);
    late.doc.transact(() => addNode(late.doc, null));
    expect((await owner.get(`/api/revisions/${revA}`)).body.content.steps).toHaveLength(2);

    // REV-01/02/03: next revision is B, a copy of A.
    const b = await owner.post(`/api/procedures/${id}/revisions`);
    expect(b.status).toBe(201);
    expect(b.body.letter).toBe('B');
    expect((await owner.post(`/api/procedures/${id}/revisions`)).status).toBe(409);
    const revB = (await owner.get(`/api/revisions/${b.body.id}`)).body;
    expect(revB.state).toBe('draft');
    expect(revB.content).toEqual(rev.content);
  });

  it('REV-04 an empty draft cannot be locked; viewers cannot lock', async () => {
    const owner = await Client.login(email('example.test'));
    const viewerEmail = email('example.test');
    const viewer = await Client.login(viewerEmail);
    const { id, revA } = await newProcedure(owner, 'Empty');
    await owner.post(`/api/procedures/${id}/shares`, { kind: 'email', email: viewerEmail, role: 'viewer' });
    expect((await viewer.post(`/api/revisions/${revA}/lock`)).status).toBe(403);
    const res = await owner.post(`/api/revisions/${revA}/lock`);
    expect(res.status).toBe(400);
    expect(res.body.error).toMatch(/at least one step/);
  });

  it('REV-07 older locked revisions show what superseded them', async () => {
    const owner = await Client.login(email('example.test'));
    const { id, revA } = await newProcedure(owner, 'Superseded');
    await author(owner, connect(owner, revA), revA);
    await owner.post(`/api/revisions/${revA}/lock`);
    const b = (await owner.post(`/api/procedures/${id}/revisions`)).body;
    await until(async () => (await owner.get(`/api/revisions/${b.id}`)).body.content.steps.length === 2);
    expect((await owner.post(`/api/revisions/${b.id}/lock`)).status).toBe(200);
    expect((await owner.get(`/api/revisions/${revA}`)).body.superseded_by).toBe('B');
    expect((await owner.get(`/api/revisions/${b.id}`)).body.superseded_by).toBeNull();
  });

  it('REV-08 drafts can be made inactive (then a new draft can start) and are never deleted', async () => {
    const owner = await Client.login(email('example.test'));
    const { id, revA } = await newProcedure(owner, 'Inactive draft');
    expect((await owner.patch(`/api/revisions/${revA}`, { inactive: true })).status).toBe(200);
    const b = await owner.post(`/api/procedures/${id}/revisions`);
    expect(b.body.letter).toBe('B');
    // REV-01: reactivating A now would make two drafts.
    expect((await owner.patch(`/api/revisions/${revA}`, { inactive: false })).status).toBe(409);
    expect((await owner.del(`/api/revisions/${revA}`)).status).toBe(404);
  });

  it('EDIT-17 a snapshot is kept for each editing session', async () => {
    const owner = await Client.login(email('example.test'));
    const { revA } = await newProcedure(owner, 'Snapshots');
    const conn = connect(owner, revA);
    await author(owner, conn, revA);
    conn.destroy();
    const list = await until(async () => {
      const l = (await owner.get(`/api/revisions/${revA}/snapshots`)).body;
      return l.length > 0 ? l : null;
    }, 5000, 'snapshot');
    const snap = (await owner.get(`/api/revisions/${revA}/snapshots/${list[0].id}`)).body;
    expect(snap.steps).toHaveLength(2);
  });
});
