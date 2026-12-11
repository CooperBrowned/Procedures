import { describe, expect, it } from 'vitest';
import { Client, email, sql } from './client';

// M13: the Workspace Durable Object — IPN settings, category trees, parts, revisions, ledger.

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function team() {
  const admin = await Client.login(email('umd.edu'));
  const ws = (await admin.post('/api/workspaces', { name: 'Parts team' })).body.id as string;
  const editorEmail = email('umd.edu');
  const viewerEmail = email('umd.edu');
  await admin.post(`/api/workspaces/${ws}/members`, { email: editorEmail, role: 'editor' });
  await admin.post(`/api/workspaces/${ws}/members`, { email: viewerEmail, role: 'viewer' });
  const editor = await Client.login(editorEmail);
  const viewer = await Client.login(viewerEmail);
  return { admin, editor, viewer, ws };
}

/** Launch vehicle (L) › Avionics (AV), Structures (ST); Ground (G) › Tools (TL). */
async function seedTree(admin: Client, ws: string) {
  const categories = [
    { id: 'cat-l', parent_id: null, code: 'L', name: 'Launch vehicle' },
    { id: 'cat-av', parent_id: 'cat-l', code: 'AV', name: 'Avionics' },
    { id: 'cat-st', parent_id: 'cat-l', code: 'ST', name: 'Structures' },
    { id: 'cat-g', parent_id: null, code: 'G', name: 'Ground' },
    { id: 'cat-tl', parent_id: 'cat-g', code: 'TL', name: 'Tools' },
  ];
  const res = await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories });
  expect(res.status).toBe(200);
}

const designed = (name: string, category_id = 'cat-av') => ({ kind: 'designed', name, category_id, form: 'count', tracking: 'serial' });
const catalogue = (name: string, category_id = 'cat-tl') => ({ kind: 'catalogue', name, category_id, form: 'count', tracking: 'none', manufacturer: 'Acme', mpn: 'AC-1' });

describe('IPN settings and categories (IPN-01..07, IPN-11)', () => {
  it('a new workspace starts with S/C letters, width 5, this year and counter 1', async () => {
    const { admin, ws } = await team();
    const s = (await admin.get(inv(ws, 'settings'))).body;
    expect(s.scheme).toEqual({ designed_letter: 'S', catalogue_letter: 'C', number_width: 5 });
    expect(s.year).toBe(new Date().getUTCFullYear() % 100);
    expect(s.next_number).toBe(1);
  });

  it('only admins edit the tree and scheme; parts go on leaves only; IPN previews', async () => {
    const { admin, editor, ws } = await team();
    expect((await editor.put(inv(ws, 'tree'), { level_widths: [1], categories: [] })).status).toBe(403);
    // Codes must match their level's width.
    const bad = await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: [{ id: 'x', parent_id: null, code: 'LL', name: 'Bad' }] });
    expect(bad.status).toBe(400);
    expect((await admin.patch(inv(ws, 'settings'), { designed_letter: 'd', catalogue_letter: 'b' })).status).toBe(200);
    await seedTree(admin, ws);
    const t = (await admin.get(inv(ws, 'tree'))).body;
    const yy = String(t.tree.year).padStart(2, '0');
    expect(t.info['cat-av']).toMatchObject({ prefix: 'LAV', leaf: true, next_designed: `D${yy}LAV_00001_A`, next_catalogue: `B${yy}LAV_00001` });
    expect(t.info['cat-l']).toMatchObject({ leaf: false, next_designed: null });
    expect((await editor.post(inv(ws, 'parts'), designed('On a branch', 'cat-l'))).status).toBe(400);
    expect((await editor.post(inv(ws, 'parts'), designed('Flight computer'))).status).toBe(201);
    // IPN-02: letters and width are fixed once a part exists.
    expect((await admin.patch(inv(ws, 'settings'), { designed_letter: 'S' })).status).toBe(409);
  });

  it('IPN-06 used categories freeze; unused ones stay editable', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    await editor.post(inv(ws, 'parts'), designed('Flight computer'));
    const tree = (await admin.get(inv(ws, 'tree'))).body.tree;
    const recode = tree.categories.map((c: any) => (c.id === 'cat-av' ? { ...c, code: 'AX' } : c));
    expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: recode })).status).toBe(400);
    const underUsed = [...tree.categories, { id: 'cat-sub', parent_id: 'cat-av', code: 'Z', name: 'Nope' }];
    expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2, 1], categories: underUsed })).status).toBe(400);
    // Renaming is always fine; so is changing an unused category's code.
    const ok = tree.categories.map((c: any) => (c.id === 'cat-av' ? { ...c, name: 'Flight electronics' } : c.id === 'cat-tl' ? { ...c, code: 'TO' } : c));
    expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: ok })).status).toBe(200);
  });
});

describe('parts (PART-01..24)', () => {
  it('create designed and catalogue parts from one counter; search by name, IPN and bare number', async () => {
    const { admin, editor, viewer, ws } = await team();
    await seedTree(admin, ws);
    const yy = String((await admin.get(inv(ws, 'settings'))).body.year).padStart(2, '0');
    const a = (await editor.post(inv(ws, 'parts'), designed('Flight computer'))).body;
    const b = (await editor.post(inv(ws, 'parts'), catalogue('Torque wrench'))).body;
    expect(a.summary.ipn).toBe(`S${yy}LAV_00001_A`);
    expect(b.summary.ipn).toBe(`C${yy}GTL_00002`);
    expect((await viewer.post(inv(ws, 'parts'), catalogue('Nope'))).status).toBe(403);

    const list = (await viewer.get(inv(ws, 'parts'))).body;
    expect(list.map((p: any) => p.name)).toEqual(['Torque wrench', 'Flight computer']);
    const byName = (await viewer.get(inv(ws, 'parts?q=torque'))).body;
    expect(byName.map((p: any) => p.id)).toEqual([b.part.id]);
    const byIpn = (await viewer.get(inv(ws, `parts?q=${encodeURIComponent(`s${yy}lav_00001`)}`))).body;
    expect(byIpn.map((p: any) => p.id)).toEqual([a.part.id]);
    const byNumber = (await viewer.get(inv(ws, 'parts?q=2'))).body;
    expect(byNumber.map((p: any) => p.id)).toContain(b.part.id);
    const byMpn = (await viewer.get(inv(ws, 'parts?q=ac-1'))).body;
    expect(byMpn.map((p: any) => p.id)).toEqual([b.part.id]);
    expect((await viewer.get(inv(ws, `ipn/${a.summary.ipn}`))).body.part_id).toBe(a.part.id);
  });

  it('outsiders get no access; viewers read only', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    const p = (await editor.post(inv(ws, 'parts'), catalogue('Rivet'))).body.part;
    const outsider = await Client.login(email('umd.edu'));
    expect((await outsider.get(inv(ws, 'parts'))).status).toBe(403);
    expect((await outsider.get(inv(ws, `parts/${p.id}`))).status).toBe(403);
  });

  it('PART-13..17 revisions: draft A, lock (final), B as a copy, supersede', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    const { part } = (await editor.post(inv(ws, 'parts'), designed('Nose cone', 'cat-st'))).body;
    const revA = part.revisions[0].id;
    await editor.patch(inv(ws, `parts/${part.id}`), { field: 'description', revision_id: revA, value: 'Fibreglass, **5:1** ogive' });
    await editor.patch(inv(ws, `parts/${part.id}`), { field: 'design_mass', revision_id: revA, value: '412.5' });
    // Only one draft at a time.
    expect((await editor.post(inv(ws, `parts/${part.id}/revisions`), {})).status).toBe(409);

    const locked = await editor.post(inv(ws, `parts/${part.id}/revisions/${revA}/lock`));
    expect(locked.status).toBe(200);
    expect(locked.body.part.revisions[0].locked).toBe(true);
    // PART-15: frozen for good; no unlock route exists.
    expect((await editor.patch(inv(ws, `parts/${part.id}`), { field: 'description', revision_id: revA, value: 'x' })).status).toBe(409);
    expect((await editor.post(inv(ws, `parts/${part.id}/revisions/${revA}/unlock`))).status).toBe(404);
    // PART-16: part-level fields stay editable.
    expect((await editor.patch(inv(ws, `parts/${part.id}`), { field: 'notes', value: 'Sand before paint' })).status).toBe(200);

    const b = await editor.post(inv(ws, `parts/${part.id}/revisions`), {});
    expect(b.status).toBe(200);
    const revB = b.body.part.revisions[1];
    expect(revB).toMatchObject({ letter: 'B', locked: false, description: 'Fibreglass, **5:1** ogive', design_mass: '412.5' });
    expect(b.body.summary.ipn.endsWith('_A')).toBe(true); // A is still current until B is locked
    await editor.post(inv(ws, `parts/${part.id}/revisions/${revB.id}/lock`));
    const after = (await editor.get(inv(ws, `parts/${part.id}`))).body;
    expect(after.part.revisions[0].superseded_by).toBe(revB.id);
    expect(after.summary.ipn.endsWith('_B')).toBe(true);
    expect(after.ipns).toHaveLength(2);
  });

  it('PART-19/20 obsolete (any editor) and void (admin, typed IPN + reason, final)', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    const { part, summary } = (await editor.post(inv(ws, 'parts'), catalogue('Wrong part'))).body;
    await editor.post(inv(ws, `parts/${part.id}/obsolete`), { value: true });
    expect((await editor.get(inv(ws, 'parts'))).body.map((p: any) => p.id)).not.toContain(part.id);
    expect((await editor.get(inv(ws, 'parts?obsolete=1'))).body.map((p: any) => p.id)).toContain(part.id);
    await editor.post(inv(ws, `parts/${part.id}/obsolete`), { value: false });

    expect((await editor.post(inv(ws, `parts/${part.id}/void`), { ipn: summary.ipn, reason: 'mistake' })).status).toBe(403);
    expect((await admin.post(inv(ws, `parts/${part.id}/void`), { ipn: 'C00XX_99999', reason: 'mistake' })).status).toBe(400);
    expect((await admin.post(inv(ws, `parts/${part.id}/void`), { ipn: summary.ipn, reason: ' ' })).status).toBe(400);
    expect((await admin.post(inv(ws, `parts/${part.id}/void`), { ipn: summary.ipn.toLowerCase(), reason: 'Created by mistake' })).status).toBe(200);
    expect((await editor.patch(inv(ws, `parts/${part.id}`), { field: 'notes', value: 'x' })).status).toBe(409);
    expect((await editor.get(inv(ws, 'parts?q=wrong'))).body).toEqual([]);
    expect((await editor.get(inv(ws, 'parts?q=wrong&void=1'))).body.map((p: any) => p.id)).toEqual([part.id]);
    // IPN-02: the number is never reused.
    const next = (await editor.post(inv(ws, 'parts'), catalogue('Right part'))).body.summary;
    expect(next.number).toBe(summary.number + 1);
  });

  it('IPN-07/08/09 a new year stamp archives the tree; revisions and re-filing take the new year', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    const year = (await admin.get(inv(ws, 'settings'))).body.year as number;
    const d = (await editor.post(inv(ws, 'parts'), designed('Fin can', 'cat-st'))).body.part;
    const c = (await editor.post(inv(ws, 'parts'), catalogue('Hex key'))).body.part;
    await editor.post(inv(ws, `parts/${d.id}/revisions/${d.revisions[0].id}/lock`));
    expect((await editor.post(inv(ws, 'year'), { year: year + 1 })).status).toBe(403);
    expect((await admin.post(inv(ws, 'year'), { year: year - 1 })).status).toBe(400);
    expect((await admin.post(inv(ws, 'year'), { year: year + 1 })).status).toBe(200);
    const old = (await admin.get(inv(ws, `tree?year=${year}`))).body;
    expect(old.archived).toBe(true);
    const fresh = (await admin.get(inv(ws, 'tree'))).body;
    expect(fresh.tree.year).toBe(year + 1);
    expect(fresh.used).toEqual({});
    const st = fresh.tree.categories.find((x: any) => x.code === 'ST').id;
    const tl = fresh.tree.categories.find((x: any) => x.code === 'TL').id;
    const yy = String(year + 1).padStart(2, '0');

    const b = await editor.post(inv(ws, `parts/${d.id}/revisions`), { category_id: st });
    expect(b.body.part.revisions[1].ipn).toBe(`S${yy}LST_${String(d.number).padStart(5, '0')}_B`);
    const refiled = await editor.post(inv(ws, `parts/${c.id}/refile`), { category_id: tl });
    expect(refiled.body.summary.ipn).toBe(`C${yy}GTL_${String(c.number).padStart(5, '0')}`);
    // The old IPN still finds the part (IPN-03).
    const oldIpn = c.filings[0].ipn;
    expect((await editor.get(inv(ws, `ipn/${oldIpn}`))).body.part_id).toBe(c.id);
  });

  it('PART-23 every change is in the part history and the ledger chain verifies; TRC-08 audited', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    const { part } = (await editor.post(inv(ws, 'parts'), catalogue('Epoxy'))).body;
    await editor.patch(inv(ws, `parts/${part.id}`), { field: 'est_price', value: '24.99' });
    await editor.patch(inv(ws, `parts/${part.id}`), { field: 'est_price', value: '26' });
    const history = (await editor.get(inv(ws, `parts/${part.id}/history`))).body;
    expect(history.map((e: any) => e.type)).toEqual(['part.field_set', 'part.field_set', 'part.created']);
    expect(history[0].payload).toMatchObject({ field: 'est_price', old: '24.99', new: '26' });
    const chain = (await admin.get(inv(ws, 'ledger/verify'))).body;
    expect(chain).toMatchObject({ ok: true });
    const audited = sql<{ action: string }>(`SELECT action FROM audit_log WHERE target_type = 'part' AND target_id = '${part.id}'`);
    expect(audited.map((r) => r.action)).toContain('part.created');
  });

  it('PART-24 copy gets a new number and remembers its source', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    const src = (await editor.post(inv(ws, 'parts'), designed('Bulkhead', 'cat-st'))).body.part;
    const copy = await editor.post(inv(ws, `parts/${src.id}/copy`));
    expect(copy.status).toBe(201);
    expect(copy.body.part).toMatchObject({ name: 'Copy of Bulkhead', copied_from: src.id, number: src.number + 1 });
    expect((await editor.get(inv(ws, `parts/${copy.body.part.id}`))).body.copied_from).toMatchObject({ id: src.id, name: 'Bulkhead' });
  });

  it('PART-06/08/09/11 parameters are searchable; suppliers set the estimated price unless one is typed', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    const { part } = (await editor.post(inv(ws, 'parts'), { ...catalogue('Laminating resin'), form: 'liquid', tracking: 'lot' })).body;
    await editor.patch(inv(ws, `parts/${part.id}`), { field: 'parameters', value: [{ name: 'Pot life', value: '25', unit: 'min' }] });
    expect((await editor.get(inv(ws, 'parts?q=pot%20life')).then((r) => r.body)).map((p: any) => p.id)).toEqual([part.id]);
    await editor.patch(inv(ws, `parts/${part.id}`), { field: 'alternates', value: [{ manufacturer: 'West System', mpn: '105' }] });
    expect((await editor.get(inv(ws, 'parts?q=west')).then((r) => r.body)).map((p: any) => p.id)).toEqual([part.id]);

    const listing = { id: 's1', supplier: 'Resin Co', sku: 'R-200', url: 'https://example.test/r', pack_amount: '200', pack_unit: 'g', price_breaks: [{ qty: '1', usd: '18.40' }], preferred: true };
    const set = await editor.patch(inv(ws, `parts/${part.id}`), { field: 'suppliers', value: [listing] });
    expect(set.status).toBe(200);
    expect(set.body.summary).toMatchObject({ price: '0.092', price_source: 'supplier' });
    // A pack in a unit a liquid can't be measured in without a density.
    expect((await editor.patch(inv(ws, `parts/${part.id}`), { field: 'suppliers', value: [{ ...listing, pack_unit: 'mL' }] })).status).toBe(400);
    await editor.patch(inv(ws, `parts/${part.id}`), { field: 'factors', value: { density: '1.1' } });
    expect((await editor.patch(inv(ws, `parts/${part.id}`), { field: 'suppliers', value: [{ ...listing, pack_unit: 'mL' }] })).status).toBe(200);
    // SEC-03/04: only web links.
    expect((await editor.patch(inv(ws, `parts/${part.id}`), { field: 'suppliers', value: [{ ...listing, url: 'javascript:alert(1)' }] })).status).toBe(400);
    const manual = await editor.patch(inv(ws, `parts/${part.id}`), { field: 'est_price', value: '0.1' });
    expect(manual.body.summary).toMatchObject({ price: '0.1', price_source: 'manual' });
  });

  it('WS-09 archived workspaces are read-only for inventory too', async () => {
    const { admin, editor, ws } = await team();
    await seedTree(admin, ws);
    await admin.patch(`/api/workspaces/${ws}`, { archived: true });
    expect((await editor.post(inv(ws, 'parts'), catalogue('Late'))).status).toBe(403);
    expect((await editor.get(inv(ws, 'parts'))).status).toBe(200);
  });
});
