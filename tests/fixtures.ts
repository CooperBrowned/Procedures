// Shared setup: a procedure with a locked revision, authored through the real editor protocol.
import * as Y from 'yjs';
import { DraftConnection } from '../web/src/lib/editor/connection';
import { addNode, addVerification, nodesOf, setVerificationField } from '../web/src/lib/editor/doc';
import { HlcClock, uuidv7 } from '../web/src/lib/ids';
import { EventFactory, type EventBody } from '../web/src/lib/run/events';
import { Client, socketFactory, until, WS_BASE } from './client';

const setText = (doc: Y.Doc, node: string, field: string, text: string) => {
  const t = nodesOf(doc).get(node)!.get(field) as Y.Text;
  doc.transact(() => {
    t.delete(0, t.length);
    t.insert(0, text);
  });
};

export interface Locked {
  procedureId: string;
  revisionId: string;
  hash: string;
  /** Node ids: step 1 (number 1.0–2.5), its substep 1.1 (text), step 2 (checkbox), step 3 (optional photo). */
  s1: string;
  s1a: string;
  s2: string;
  s3: string;
  num: string;
  txt: string;
  chk: string;
  img: string;
}

export async function lockedProcedure(owner: Client, title = 'Run me'): Promise<Locked> {
  const procedureId = (await owner.post('/api/procedures', { title })).body.id as string;
  const revisionId = (await owner.get(`/api/procedures/${procedureId}`)).body.revisions[0].id as string;
  const conn = new DraftConnection(`${WS_BASE}/api/revisions/${revisionId}/ws`, new Y.Doc(), socketFactory(owner));
  try {
    await until(() => conn.editable, 5000, 'editable');
    const doc = conn.doc;
    const s1 = addNode(doc, null);
    setText(doc, s1, 'title', 'Measure');
    const num = addVerification(doc, s1, 'number')!;
    setVerificationField(doc, s1, num, 'label', 'Resistance');
    setVerificationField(doc, s1, num, 'min', '1.0');
    setVerificationField(doc, s1, num, 'max', '2.5');
    const s1a = addNode(doc, s1);
    setText(doc, s1a, 'title', 'Record lot');
    const txt = addVerification(doc, s1a, 'text')!;
    setVerificationField(doc, s1a, txt, 'label', 'Lot');
    const s2 = addNode(doc, null);
    setText(doc, s2, 'title', 'Weigh');
    const chk = addVerification(doc, s2, 'checkbox')!;
    setVerificationField(doc, s2, chk, 'label', 'Weighed');
    const s3 = addNode(doc, null);
    setText(doc, s3, 'title', 'Photo');
    const img = addVerification(doc, s3, 'image')!;
    setVerificationField(doc, s3, img, 'label', 'Setup photo');
    setVerificationField(doc, s3, img, 'optional', true);
    await until(async () => (await owner.get(`/api/revisions/${revisionId}`)).body.content.steps.length === 3, 5000, 'server content');
    const lock = await owner.post(`/api/revisions/${revisionId}/lock`);
    if (lock.status !== 200) throw new Error(`lock failed: ${JSON.stringify(lock.body)}`);
    return { procedureId, revisionId, hash: lock.body.hash, s1, s1a, s2, s3, num, txt, chk, img };
  } finally {
    conn.destroy();
  }
}

/** A device with its own id and clock. */
export const device = () => new EventFactory(uuidv7(), new HlcClock());

export async function startRun(c: Client, dev: EventFactory, p: Locked, extra: Partial<{ name: string; assignees: string[] }> = {}) {
  const runId = uuidv7();
  const created = dev.make(runId, {
    type: 'run.created',
    payload: { revision_id: p.revisionId, content_hash: p.hash, name: extra.name ?? 'Test run', deadline: null, assignees: extra.assignees ?? [] },
  });
  const res = await c.post('/api/runs', { event: created });
  return { runId, res };
}

export async function submit(c: Client, dev: EventFactory, runId: string, ...bodies: EventBody[]) {
  const events = bodies.map((b) => dev.make(runId, b));
  const res = await c.post(`/api/runs/${runId}/events`, { events });
  return { events, res, results: res.body.results as { id: string; status: string; reason?: string }[] };
}
