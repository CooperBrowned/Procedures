import { describe, expect, it } from 'vitest';
import { Client, email } from './client';
import { inv } from './make-fixtures';

// M19, INV-05: every inventory limit is enforced by the server, whatever the client sends.

async function workspace() {
  const c = await Client.login(email('umd.edu'), 'Limits');
  const ws = (await c.post('/api/workspaces', { name: 'Limits' })).body.id as string;
  return { c, ws };
}

const tree = (widths: number[]) => {
  const categories = widths.map((_, i) => ({ id: `c${i}`, parent_id: i ? `c${i - 1}` : null, code: 'A'.repeat(widths[i]!), name: `Level ${i + 1}` }));
  return { level_widths: widths, categories };
};

describe('Limits (INV-05)', () => {
  it('INV-05 category depth 6 and code width 1–3', async () => {
    const { c, ws } = await workspace();
    expect((await c.put(inv(ws, 'tree'), tree([1, 1, 1, 1, 1, 1]))).status).toBe(200);
    const deep = await c.put(inv(ws, 'tree'), tree([1, 1, 1, 1, 1, 1, 1]));
    expect(deep.status).toBe(400);
    for (const w of [[0], [4]]) {
      const r = await c.put(inv(ws, 'tree'), { level_widths: w, categories: [] });
      expect(r.status, JSON.stringify(w)).toBe(400);
    }
    expect((await c.put(inv(ws, 'tree'), tree([3, 2]))).status).toBe(200);
  });

  it('INV-05 50 parameters per part, 500 BOM lines, BOM depth 16', async () => {
    const { c, ws } = await workspace();
    await c.put(inv(ws, 'tree'), { level_widths: [1], categories: [{ id: 'x', parent_id: null, code: 'X', name: 'Things' }] });
    const make = (body: Record<string, unknown>) => c.post(inv(ws, 'parts'), { category_id: 'x', form: 'count', tracking: 'none', ...body });
    const params = (n: number) => Array.from({ length: n }, (_, i) => ({ name: `P${i}`, value: String(i) }));
    expect((await make({ kind: 'catalogue', name: 'Fifty', parameters: params(50) })).status).toBe(201);
    const tooMany = await make({ kind: 'catalogue', name: 'Fifty-one', parameters: params(51) });
    expect(tooMany.status).toBe(400);
    expect(tooMany.body.error).toMatch(/at most 50 parameters/);

    const bolt = (await make({ kind: 'catalogue', name: 'Bolt' })).body.part;
    const top = (await make({ kind: 'designed', name: 'Top' })).body.part;
    const lines = (n: number) => Array.from({ length: n }, () => ({ child_part_id: bolt.id, qty: '1' }));
    const bom = (p: any, l: unknown[]) => c.put(inv(ws, `parts/${p.id}/revisions/${p.revisions[0].id}/bom`), { lines: l });
    expect((await bom(top, lines(500))).status).toBe(200);
    const over = await bom(top, lines(501));
    expect(over.status).toBe(400);
    expect(over.body.error).toMatch(/at most 500 lines/);

    // A chain of designed parts, each using the next: 16 levels below the top is the most.
    const chain = [];
    for (let i = 0; i < 18; i++) chain.push((await make({ kind: 'designed', name: `Level ${i}` })).body.part);
    let refused: any = null;
    for (let i = chain.length - 2; i >= 0; i--) {
      const r = await bom(chain[i], [{ child_part_id: chain[i + 1].id, qty: '1' }]);
      if (r.status !== 200) {
        refused = { level: i, r };
        break;
      }
    }
    expect(refused, 'some level is refused').not.toBeNull();
    expect(refused.r.status).toBe(400);
    expect(refused.r.body.error).toMatch(/16/);
    expect(refused.level).toBe(0);
  });

  it('INV-05 20 outputs per procedure and location depth 16', async () => {
    const { c, ws } = await workspace();
    await c.put(inv(ws, 'tree'), { level_widths: [1], categories: [{ id: 'x', parent_id: null, code: 'X', name: 'Things' }] });
    const outputs = [];
    for (let i = 0; i < 21; i++) {
      const p = (await c.post(inv(ws, 'parts'), { kind: 'catalogue', name: `Out ${i}`, category_id: 'x', form: 'count', tracking: 'none' })).body.part;
      outputs.push({ part_id: p.id, revision_id: null, qty: '1', name: p.name, ipn: '' });
    }
    const spec = (n: number) => ({ spec: { outputs: outputs.slice(0, n), materials: [], installs: [], uninstalls: [] } });
    const ok = await c.post(inv(ws, 'make/derive'), spec(20));
    expect(ok.status).toBe(200);
    expect(JSON.stringify(ok.body.problems ?? [])).not.toMatch(/at most 20/);
    const over = await c.post(inv(ws, 'make/derive'), spec(21));
    expect(JSON.stringify(over.body)).toMatch(/at most 20 different parts/);

    // Locations: up to 16 levels below Storage.
    let parent: string | null = null;
    let made = 0;
    let last: any = null;
    for (let i = 0; i < 17; i++) {
      last = await c.post(inv(ws, 'locations'), { name: `L${i}`, ...(parent ? { parent_id: parent } : {}) });
      if (last.status !== 201 && last.status !== 200) break;
      parent = last.body.location.id;
      made++;
    }
    expect(made).toBe(16);
    expect(last.status).toBe(400);
    expect(last.body.error).toMatch(/16/);
  });

  it('SEC-02 an import bigger than 256 KB goes through; one over 8 MB, or over 5,000 rows, does not', async () => {
    const { c, ws } = await workspace();
    await c.put(inv(ws, 'tree'), { level_widths: [1], categories: [{ id: 'x', parent_id: null, code: 'X', name: 'Things' }] });
    const rows = (n: number, pad: number) => Array.from({ length: n }, (_, i) => ({ name: `Part ${i}`, description: 'd'.repeat(pad), category: 'x', tracking: 'none', qty: '1', location: 'Storage' }));
    const big = { rows: rows(2000, 200), apply: false, categories: { x: 'x' } };
    expect(JSON.stringify(big).length).toBeGreaterThan(256 * 1024);
    const ok = await c.req('POST', inv(ws, 'import'), big);
    expect(ok.status, JSON.stringify(ok.body).slice(0, 300)).toBe(200);
    const huge = await c.req('POST', inv(ws, 'import'), { rows: rows(4000, 2200), apply: false });
    expect(huge.status).toBe(413);
    const many = await c.req('POST', inv(ws, 'import'), { rows: rows(5001, 0), apply: false, categories: { x: 'x' } });
    expect(many.status).toBe(400);
    // Other inventory requests keep the 256 KB limit.
    const fat = await c.req('POST', inv(ws, 'parts'), { kind: 'catalogue', name: 'Fat', category_id: 'x', form: 'count', tracking: 'none', notes: 'n'.repeat(300 * 1024) });
    expect(fat.status).toBe(413);
  });
});
