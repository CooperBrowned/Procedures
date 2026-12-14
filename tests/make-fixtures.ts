import * as Y from 'yjs';
import { expect } from 'vitest';
import { DraftConnection } from '../web/src/lib/editor/connection';
import type { MakeSpec } from '../web/src/lib/editor/content';
import { addNode, addVerification, nodesOf, setMake, setVerificationField } from '../web/src/lib/editor/doc';
import { uuidv7 } from '../web/src/lib/ids';
import { Client, email, socketFactory, until, WS_BASE } from './client';
import { device } from './fixtures';

// Shared by the make (M16) and traceability (M18) tests.

export const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

export async function workspace() {
  const c = await Client.login(email('umd.edu'), 'Maker');
  const ws = (await c.post('/api/workspaces', { name: 'Build shop' })).body.id as string;
  await c.put(inv(ws, 'tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
    ],
  });
  // RAW-15: liquid raw material's lots are filed too, so `add` files them like pieces.
  const materials = new Set<string>();
  const part = async (body: Record<string, unknown>) => {
    const r = await c.post(inv(ws, 'parts'), { category_id: 'e-pw', form: 'count', ...body });
    if (r.status !== 201) throw new Error(JSON.stringify(r.body));
    if (r.body.part.kind === 'raw') materials.add(r.body.part.id);
    return r.body.part;
  };
  const lock = async (p: any) => (await c.post(inv(ws, `parts/${p.id}/revisions/${p.revisions.at(-1).id}/lock`))).body.part ?? p;
  // RAW-12: material pieces must be filed; tests that care about where pass `filed` themselves.
  const year = (await c.get(inv(ws, 'tree'))).body.tree.year as number;
  const add = (body: Record<string, unknown>) =>
    c.post(inv(ws, 'stock'), { location_id: 'root', ...((body.size || materials.has(body.part_id as string)) && !('filed' in body) ? { filed: { year, category_id: 'e-pw', reserved: false } } : {}), ...body });
  return { c, ws, part, lock, add, year };
}

export interface Draft {
  procedureId: string;
  revisionId: string;
  step: string;
  partCheck?: string;
  numberCheck?: string;
}

/** A procedure in `ws` with one step, optional part and number checks, and a make spec. */
export async function procedure(c: Client, ws: string, spec: MakeSpec, checks: { part?: string; number?: { input: string; unit: string } } = {}): Promise<Draft> {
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

export async function editMake(c: Client, revisionId: string, spec: MakeSpec) {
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

export const line = (p: any, qty: string, rev = true) => ({ part_id: p.id, revision_id: rev ? p.revisions.at(-1).id : null, qty, name: p.name, ipn: '' });
export const spec = (s: Partial<MakeSpec>): MakeSpec => ({ outputs: [], materials: [], installs: [], uninstalls: [], ...s });

export async function start(c: Client, revisionId: string, hash: string) {
  const dev = device();
  const runId = uuidv7();
  const created = dev.make(runId, { type: 'run.created', payload: { revision_id: revisionId, content_hash: hash, name: 'Pack run', deadline: null, assignees: [] } });
  const r = await c.post('/api/runs', { event: created });
  expect(r.status, JSON.stringify(r.body)).toBe(201);
  return { dev, runId };
}
