import { describe, expect, it } from 'vitest';
import { Client, email } from './client';

// M17: QR short links and search across workspaces (LBL-01, LBL-05).

const inv = (ws: string, path: string) => `/api/workspaces/${ws}/inv/${path}`;

async function shop(name = 'Label shop') {
  const c = await Client.login(email('umd.edu'), 'Labeler');
  const ws = (await c.post('/api/workspaces', { name })).body.id as string;
  await c.put(inv(ws, 'tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
      { id: 'e-sn', parent_id: 'e', code: 'SN', name: 'Sensors' },
    ],
  });
  return { c, ws };
}

describe('labels (LBL-01, LBL-05)', () => {
  it('LBL-01 a QR code opens the record for members, still after re-filing, and only for them', async () => {
    const { c, ws } = await shop();
    const part = (await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: 'Buck converter', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body.part;
    const item = (await c.post(inv(ws, 'stock'), { part_id: part.id, qty: '1', location_id: 'root' })).body.items[0];
    const shelf = (await c.post(inv(ws, 'locations'), { name: 'Shelf A' })).body.location;

    const r = await c.post(`/api/workspaces/${ws}/qr`, {
      records: [
        { kind: 'part', id: part.id },
        { kind: 'item', id: item.id },
        { kind: 'location', id: shelf.id },
      ],
    });
    expect(r.status, JSON.stringify(r.body)).toBe(200);
    const codes = r.body.map((x: any) => x.code);
    expect(codes.every((x: string) => /^[2-9a-hjkmnp-z]{8}$/.test(x))).toBe(true);
    expect(new Set(codes).size).toBe(3);
    // Asking again gives the same codes.
    const again = await c.post(`/api/workspaces/${ws}/qr`, { records: [{ kind: 'item', id: item.id }] });
    expect(again.body[0].code).toBe(codes[1]);

    expect((await c.get(`/api/q/${codes[0]}`)).body).toEqual({ workspace_id: ws, kind: 'part', id: part.id });
    expect((await c.get(`/api/q/${codes[1].toUpperCase()}`)).body).toEqual({ workspace_id: ws, kind: 'item', id: item.id });
    expect((await c.get(`/api/q/${codes[2]}`)).body).toEqual({ workspace_id: ws, kind: 'location', id: shelf.id });

    // Moving it to another category (in a new year's tree, too) changes what's written beside
    // its number, not where the label points.
    const year = (await c.get(inv(ws, 'tree'))).body.tree.year as number;
    expect((await c.post(inv(ws, 'year'), { year: year + 1 })).status).toBe(200);
    const sn = (await c.get(inv(ws, 'tree'))).body.tree.categories.find((x: any) => x.code === 'SN').id;
    const moved = await c.post(inv(ws, `parts/${part.id}/category`), { category_id: sn });
    expect(moved.status).toBe(200);
    expect((await c.get(`/api/q/${codes[0]}`)).body.id).toBe(part.id);

    // Strangers learn nothing, unknown codes look the same, and records must exist.
    const stranger = await Client.login(email('example.test'), 'Stranger');
    const theirs = await stranger.get(`/api/q/${codes[0]}`);
    const unknown = await c.get('/api/q/zzzzzzzz');
    expect(theirs.status).toBe(unknown.status);
    expect(theirs.status).toBeGreaterThanOrEqual(400);
    expect((await stranger.post(`/api/workspaces/${ws}/qr`, { records: [{ kind: 'part', id: part.id }] })).status).toBeGreaterThanOrEqual(400);
    expect((await c.post(`/api/workspaces/${ws}/qr`, { records: [{ kind: 'part', id: 'nope' }] })).status).toBe(404);
    expect((await c.post(`/api/workspaces/${ws}/qr`, { records: [{ kind: 'procedure', id: part.id }] })).status).toBe(400);
  });

  it('LBL-05 one search finds parts and stock by name, IPN, number, MPN, SKU and parameter, in my workspaces only', async () => {
    const { c, ws } = await shop('Search shop A');
    const ws2 = (await c.post('/api/workspaces', { name: 'Search shop B' })).body.id as string;
    await c.put(inv(ws2, 'tree'), { level_widths: [1, 2], categories: [{ id: 'm', parent_id: null, code: 'M', name: 'Mech' }, { id: 'm-fs', parent_id: 'm', code: 'FS', name: 'Fasteners' }] });
    const tag = `zq${Date.now() % 100000}`;
    const reg = (await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: `Regulator ${tag}`, category_id: 'e-pw', form: 'count', tracking: 'lot', manufacturer: 'TI', mpn: `LM${tag}` })).body.part;
    await c.patch(inv(ws, `parts/${reg.id}`), { field: 'suppliers', value: [{ id: 's1', supplier: 'Digi', sku: `SKU-${tag}`, url: 'https://example.test/x', pack_amount: '1', pack_unit: 'ea', price_breaks: [{ qty: '1', usd: '2' }], preferred: true }] });
    await c.patch(inv(ws, `parts/${reg.id}`), { field: 'parameters', value: [{ name: 'Vout', value: `${tag}`, unit: 'V' }] });
    await c.post(inv(ws, 'stock'), { part_id: reg.id, qty: '5', location_id: 'root' });
    const bolt = (await c.post(inv(ws2, 'parts'), { kind: 'catalogue', name: `Bolt ${tag}`, category_id: 'm-fs', form: 'count', tracking: 'none' })).body.part;

    const find = async (cl: Client, q: string) => (await cl.get(`/api/search/inventory?q=${encodeURIComponent(q)}`)).body as any[];
    const partIds = (res: any[]) => res.flatMap((w) => w.parts.map((p: any) => p.id)).sort();

    const byName = await find(c, tag);
    expect(byName.map((w) => w.workspace.name).sort()).toEqual(['Search shop A', 'Search shop B']);
    expect(partIds(byName)).toEqual([reg.id, bolt.id].sort());
    expect(byName.find((w) => w.workspace.id === ws).items.map((i: any) => i.item.part_id)).toEqual([reg.id]);
    const regSummary = byName.flatMap((w) => w.parts).find((p: any) => p.id === reg.id);
    // Its number finds it in its own workspace (each workspace counts its own numbers, so the
    // other may have a part with the same one).
    expect(partIds(await find(c, regSummary.ipn))).toContain(reg.id);
    expect((await find(c, regSummary.ipn)).find((w) => w.workspace.id === ws).parts.map((p: any) => p.id)).toEqual([reg.id]);
    expect(partIds(await find(c, String(reg.number).padStart(5, '0')))).toContain(reg.id);
    expect(partIds(await find(c, `LM${tag}`))).toEqual([reg.id]);
    expect(partIds(await find(c, `SKU-${tag}`))).toEqual([reg.id]);
    expect(partIds(await find(c, `vout ${tag}`))).toEqual([reg.id]);
    expect(partIds(await find(c, 'LT1'))).toEqual([]);
    expect(byName.length).toBe(2);

    // Someone else sees nothing from these workspaces.
    const other = await Client.login(email('example.test'), 'Other');
    expect(await find(other, tag)).toEqual([]);
  });
});
