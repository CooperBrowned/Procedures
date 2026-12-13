import { createHash, randomBytes } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { BASE, Client, email, sql } from './client';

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
  it('a new workspace starts with S/C/R/M letters, width 5, this year and counter 1', async () => {
    const { admin, ws } = await team();
    const s = (await admin.get(inv(ws, 'settings'))).body;
    expect(s.scheme).toEqual({ designed_letter: 'S', catalogue_letter: 'C', raw_letter: 'R', mix_letter: 'M', number_width: 5 });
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
    // A level below every filed part can be added: no part number holds a code for it.
    const deeper = [...ok, { id: 'cat-hx', parent_id: 'cat-tl', code: 'HX', name: 'Hex keys' }];
    expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2, 2], categories: deeper })).status).toBe(200);
    // A level a part is filed at keeps its length.
    const wider = deeper.map((c: any) => (c.parent_id && c.id !== 'cat-hx' ? { ...c, code: `${c.code}X` } : c));
    const refused = await admin.put(inv(ws, 'tree'), { level_widths: [1, 3, 2], categories: wider });
    expect(refused.status).toBe(400);
    expect(refused.body.error).toMatch(/code length of level 2/);
    // The filed part's number still reads the same in the deeper tree.
    const yy = String(tree.year).padStart(2, '0');
    expect((await admin.get(inv(ws, `parts?q=${encodeURIComponent(`S${yy}LAV_00001_A`)}`))).body.map((p: any) => p.name)).toEqual(['Flight computer']);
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
    // The copy dialog names it and may pick another category; an unknown one is refused.
    const named = await editor.post(inv(ws, `parts/${src.id}/copy`), { name: 'Bulkhead, aft', category_id: 'cat-st' });
    expect(named.status).toBe(201);
    expect(named.body.part.name).toBe('Bulkhead, aft');
    expect((await editor.post(inv(ws, `parts/${src.id}/copy`), { category_id: 'nope' })).status).toBe(400);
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

describe('Photos and parameter templates (PART-04, PART-06)', () => {
  async function upload(c: Client, query: string) {
    const bytes = new Uint8Array(randomBytes(1024));
    const sha = `sha256:${createHash('sha256').update(bytes).digest('hex')}`;
    const res = await fetch(`${BASE}/api/images?${query}&variant=compressed&sha256=${sha}&width=4&height=4`, {
      method: 'POST',
      headers: { Cookie: c.cookie, Origin: BASE, 'Content-Type': 'image/jpeg' },
      body: bytes,
    });
    return { status: res.status, sha };
  }

  it('PART-04 photos upload to the workspace; members see them, outsiders and viewers-turned-uploaders do not', async () => {
    const { admin, editor, viewer, ws } = await team();
    await seedTree(admin, ws);
    const part = (await editor.post(inv(ws, 'parts'), catalogue('Torque wrench'))).body.part;
    const up = await upload(editor, `workspace_id=${ws}`);
    expect(up.status).toBe(201);
    expect((await upload(viewer, `workspace_id=${ws}`)).status).toBe(403);
    const r = await editor.patch(inv(ws, `parts/${part.id}`), { field: 'photos', value: [up.sha] });
    expect(r.status).toBe(200);
    expect(r.body.part.photos).toEqual([up.sha]);
    expect((await editor.patch(inv(ws, `parts/${part.id}`), { field: 'photos', value: ['https://example.com/a.jpg'] })).status).toBe(400);
    // IMG-07: every member can load it; someone outside the workspace can't.
    const get = (c: Client) => fetch(`${BASE}/api/images/${up.sha}`, { headers: { Cookie: c.cookie } }).then((x) => x.status);
    expect(await get(viewer)).toBe(200);
    expect(await get(admin)).toBe(200);
    const outsider = await Client.login(email('gmail.com'));
    expect(await get(outsider)).toBe(404);
    expect((await upload(outsider, `workspace_id=${ws}`)).status).toBe(403);
    // A designed part keeps photos per revision.
    const d = (await editor.post(inv(ws, 'parts'), designed('Nose cone'))).body.part;
    const dr = await editor.patch(inv(ws, `parts/${d.id}`), { field: 'photos', revision_id: d.revisions[0].id, value: [up.sha] });
    expect(dr.body.part.revisions[0].photos).toEqual([up.sha]);
  });

  it('PART-06 categories prompt for parameters; parts can be filtered on them', async () => {
    const { admin, editor, ws } = await team();
    const categories = [
      { id: 'e', parent_id: null, code: 'E', name: 'Electronics', params: [{ name: 'Voltage', unit: 'V' }] },
      { id: 'e-r', parent_id: 'e', code: 'RS', name: 'Resistors', params: [{ name: 'Resistance', unit: 'Ω' }, { name: 'Package', unit: null }] },
    ];
    expect((await editor.put(inv(ws, 'tree'), { level_widths: [1, 2], categories })).status).toBe(403);
    expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories })).status).toBe(200);
    const tree = (await editor.get(inv(ws, 'tree'))).body.tree;
    expect(tree.categories[1].params.map((p: any) => p.name)).toEqual(['Resistance', 'Package']);
    const dup = [{ ...categories[0], params: [{ name: 'Voltage' }, { name: 'voltage' }] }, categories[1]];
    expect((await admin.put(inv(ws, 'tree'), { level_widths: [1, 2], categories: dup })).status).toBe(400);

    const resistor = (value: string, pkg: string) =>
      editor.post(inv(ws, 'parts'), {
        kind: 'catalogue',
        name: `${value} ${pkg}`,
        category_id: 'e-r',
        form: 'count',
        tracking: 'none',
        parameters: [
          { name: 'Resistance', value, unit: 'Ω' },
          { name: 'Package', value: pkg, unit: null },
          { name: 'Voltage', value: '', unit: 'V' }, // left blank: dropped
        ],
      });
    const a = (await resistor('4700', '0603')).body.part;
    await resistor('10000', '0603');
    await resistor('100', '0402');
    expect(a.parameters.map((p: any) => p.name)).toEqual(['Resistance', 'Package']);

    const names = async (...filters: string[]) =>
      (await editor.get(inv(ws, `parts?${filters.map((f) => `param=${encodeURIComponent(f)}`).join('&')}`))).body.map((p: any) => p.name).sort();
    expect(await names('Resistance=1000..20000')).toEqual(['10000 0603', '4700 0603']);
    expect(await names('Resistance=..1000', 'package=0402')).toEqual(['100 0402']);
    expect(await names('Resistance=4700.0')).toEqual(['4700 0603']);
    expect(await names('Package=0805')).toEqual([]);
    // Search covers parameters too.
    expect((await editor.get(inv(ws, 'parts?q=0402'))).body.map((p: any) => p.name)).toEqual(['100 0402']);
  });

  it('PART-06 a required parameter must be given and can\'t be cleared; older parts just lack it', async () => {
    const { admin, editor, ws } = await team();
    const tree = (required: boolean) => ({
      level_widths: [1, 2],
      categories: [
        { id: 'm', parent_id: null, code: 'M', name: 'Material' },
        { id: 'm-al', parent_id: 'm', code: 'AL', name: 'Aluminium', params: [{ name: 'Alloy', unit: null, required }, { name: 'Spec', unit: null }] },
      ],
    });
    expect((await admin.put(inv(ws, 'tree'), tree(false))).status).toBe(200);
    const make = (name: string, parameters: unknown[]) => editor.post(inv(ws, 'parts'), { kind: 'catalogue', name, category_id: 'm-al', form: 'count', tracking: 'none', parameters });
    const older = (await make('Old bar', [])).body.part;
    expect((await admin.put(inv(ws, 'tree'), tree(true))).status).toBe(200);
    expect((await editor.get(inv(ws, 'tree'))).body.tree.categories[1].params[0]).toEqual({ name: 'Alloy', unit: null, required: true });

    const none = await make('No alloy', [{ name: 'Alloy', value: '  ', unit: null }]);
    expect([none.status, none.body.error]).toEqual([400, 'this category needs Alloy']);
    const bar = (await make('6061 bar', [{ name: 'Alloy', value: '6061-T6', unit: null }])).body.part;
    expect(bar.parameters).toEqual([{ name: 'Alloy', value: '6061-T6', unit: null }]);
    const clear = await editor.patch(inv(ws, `parts/${bar.id}`), { field: 'parameters', value: [{ name: 'Alloy', value: '', unit: null }] });
    expect([clear.status, clear.body.error]).toEqual([400, 'this category needs Alloy']);
    expect((await editor.patch(inv(ws, `parts/${bar.id}`), { field: 'parameters', value: [] })).status).toBe(400);
    expect((await editor.patch(inv(ws, `parts/${bar.id}`), { field: 'parameters', value: [{ name: 'alloy', value: '7075-T6', unit: null }] })).status).toBe(200);
    // A part filed before it was required can still change its other parameters.
    expect((await editor.patch(inv(ws, `parts/${older.id}`), { field: 'parameters', value: [{ name: 'Spec', value: 'AMS 4027', unit: null }] })).status).toBe(200);
  });
});
