import { describe, expect, it } from 'vitest';
import { Client, email } from './client';
import { inv } from './make-fixtures';

// M19, INV-04: a workspace at the stated volumes (10,000 parts, 50,000 stock items) stays
// responsive, and everyday operations fit the free plan's 100,000 DO rows written a day at
// 500 ledger events a day. Slow (several minutes), so it runs only with LOAD=1:
//   LOAD=1 npx vitest run --config tests/vitest.config.mts load
// Results go to stdout; docs/load-test.md records the last run.

const PARTS = Number(process.env.LOAD_PARTS ?? 10_000);
const ITEMS = Number(process.env.LOAD_ITEMS ?? 50_000);
const CHUNK = 5_000;
const ROWS_PER_DAY = 100_000;
const EVENTS_PER_DAY = 500;

const rowsWritten = (r: { headers: Headers }) => Number(r.headers.get('x-rows-written') ?? NaN);

async function timed<T>(fn: () => Promise<T>): Promise<[T, number]> {
  const t = performance.now();
  const v = await fn();
  return [v, Math.round(performance.now() - t)];
}

describe.skipIf(!process.env.LOAD)('Load (INV-04)', () => {
  it(
    'INV-04 10,000 parts and 50,000 stock items',
    async () => {
      const c = await Client.login(email('umd.edu'), 'Load');
      const ws = (await c.post('/api/workspaces', { name: 'Load' })).body.id as string;
      const cats = Array.from({ length: 20 }, (_, i) => ({ id: `c${i}`, parent_id: 'top', code: String.fromCharCode(65 + i), name: `Cat ${i}` }));
      await c.put(inv(ws, 'tree'), { level_widths: [1, 1], categories: [{ id: 'top', parent_id: null, code: 'E', name: 'Everything' }, ...cats] });
      const report: Record<string, unknown> = {};

      // Seed: lot-tracked parts with one lot each, then more lots of the same parts.
      let seedRows = 0;
      let seedMs = 0;
      let seedWrites = 0;
      for (let start = 0; start < PARTS; start += CHUNK) {
        const rows = Array.from({ length: Math.min(CHUNK, PARTS - start) }, (_, k) => {
          const i = start + k;
          return { name: `Part ${i}`, mpn: `MPN-${i}`, category: `c${i % 20}`, tracking: 'lot', qty: String(1 + (i % 50)), location: 'Storage', unit_price: '0.10' };
        });
        const [r, ms] = await timed(() => c.req('POST', inv(ws, 'import'), { rows, apply: true, categories: Object.fromEntries(cats.map((x) => [x.id, x.id])) }));
        expect(r.status, JSON.stringify(r.body).slice(0, 500)).toBe(200);
        seedRows += rows.length;
        seedMs += ms;
        seedWrites += rowsWritten(r);
      }
      for (let made = PARTS; made < ITEMS; made += CHUNK) {
        const rows = Array.from({ length: Math.min(CHUNK, ITEMS - made) }, (_, k) => ({ mpn: `MPN-${(made + k) % PARTS}`, qty: '5', location: 'Storage' }));
        const [r, ms] = await timed(() => c.req('POST', inv(ws, 'import'), { rows, apply: true }));
        expect(r.status, JSON.stringify(r.body).slice(0, 500)).toBe(200);
        seedRows += rows.length;
        seedMs += ms;
        seedWrites += rowsWritten(r);
      }
      report.seed = { rows: seedRows, ms: seedMs, ms_per_row: +(seedMs / seedRows).toFixed(2), rows_written: seedWrites, rows_written_per_row: +(seedWrites / seedRows).toFixed(1) };

      // Reads at volume.
      const pick = Math.floor(PARTS * 0.4242);
      const parts = (await c.get(inv(ws, `parts?q=${encodeURIComponent(`part ${pick}`)}`))).body;
      const part = parts[0];
      const items = (await c.get(inv(ws, `parts/${part.id}/stock`))).body.items;
      const reads: Record<string, string> = {
        'parts list': inv(ws, 'parts'),
        'search by name': inv(ws, `parts?q=part%20${PARTS - 1}`),
        'search by MPN': inv(ws, 'parts?q=mpn-777'),
        'search by bare number': inv(ws, `parts?q=${pick}`),
        'one part': inv(ws, `parts/${part.id}`),
        "a part's stock": inv(ws, `parts/${part.id}/stock`),
        'stock list': inv(ws, 'stock'),
        'stock search': inv(ws, 'stock?q=part%201234'),
        'one stock item': inv(ws, `stock/${items[0].item.id}`),
        'reverse trace': inv(ws, `stock/${items[0].item.id}/trace`),
        'low stock': inv(ws, 'low-stock'),
        'location Storage': inv(ws, 'locations/root'),
        'parts CSV (10,000)': inv(ws, 'parts?format=csv'),
        'stock-on-hand CSV (50,000)': inv(ws, 'stock.csv'),
        'ledger verify (all entries)': inv(ws, 'ledger/verify'),
      };
      const readMs: Record<string, number> = {};
      for (const [name, path] of Object.entries(reads)) {
        const [r, ms] = await timed(() => c.get(path));
        expect(r.status, name).toBe(200);
        readMs[name] = ms;
      }
      report.reads_ms = readMs;

      // Everyday writes: rows written per operation.
      const writes: Record<string, number> = {};
      const w = async (name: string, method: string, path: string, body?: unknown) => {
        const r = await c.req(method, path, body);
        expect(r.status, `${name}: ${JSON.stringify(r.body).slice(0, 300)}`).toBeLessThan(300);
        writes[name] = rowsWritten(r);
        return r.body;
      };
      const np = await w('create a part', 'POST', inv(ws, 'parts'), { kind: 'catalogue', name: 'New thing', category_id: 'c1', form: 'count', tracking: 'none' });
      await w('edit a field', 'PATCH', inv(ws, `parts/${np.part.id}`), { field: 'notes', value: 'hello' });
      const added = await w('add stock', 'POST', inv(ws, 'stock'), { part_id: np.part.id, qty: '10', location_id: 'root' });
      const shelf = (await c.post(inv(ws, 'locations'), { name: 'Shelf' })).body.location;
      const itemId = added.items[0].id;
      await w('move', 'POST', inv(ws, `stock/${itemId}/move`), { to_location_id: shelf.id });
      await w('adjust', 'POST', inv(ws, `stock/${itemId}/adjust`), { qty: '9', reason: 'Counted' });
      await w('use up', 'POST', inv(ws, `stock/${itemId}/use-up`), { qty: '1', reason: 'Used' });
      report.rows_written_per_op = writes;
      const avg = Object.values(writes).reduce((a, b) => a + b, 0) / Object.values(writes).length;
      report.budget = {
        average_rows_per_event: +avg.toFixed(1),
        rows_per_day_at_500_events: Math.round(avg * EVENTS_PER_DAY),
        share_of_free_daily_rows: `${((avg * EVENTS_PER_DAY * 100) / ROWS_PER_DAY).toFixed(1)}%`,
        import_rows_per_day_within_budget: Math.floor(ROWS_PER_DAY / (seedWrites / seedRows)),
      };
      console.log(`INV-04 load test\n${JSON.stringify(report, null, 2)}`);
      // 500 events a day must fit in the free plan's rows written.
      expect(avg * EVENTS_PER_DAY).toBeLessThan(ROWS_PER_DAY);
    },
    60 * 60 * 1000,
  );
});
