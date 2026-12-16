import { expect, test, type Page } from '@playwright/test';

// UI-09: Home lists what I edited, opened or worked on last — procedures, runs, parts and stock —
// the same on every device, and each row opens its page.

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

test('ui_09 home shows my recent procedures, parts and stock', async ({ page }) => {
  await page.goto('/');
  const email = `recent-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Recent bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  const proc = await api(page, 'POST', '/api/procedures', { title: 'Motor case prep', workspace_id: ws });
  expect(proc.status).toBe(201);
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
    ],
  });
  const part = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'Ematch lead', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body;
  const item = (await api(page, 'POST', inv('stock'), { part_id: part.part.id, qty: '1', location_id: 'root' })).body.items[0];

  await page.goto(`/w/${ws}`);
  await expect(page.getByRole('heading', { name: 'Recent', exact: true })).toBeVisible();
  const list = page.locator('ul.recent');
  const rows = list.locator('li');
  await expect(rows).toHaveCount(3);
  // Newest first: the stock item, the part, then the procedure.
  await expect(rows.nth(0)).toContainText(`Ematch lead ${item.serial}`);
  await expect(rows.nth(0)).toContainText(/Stock · .* · Edited just now/);
  await expect(rows.nth(1)).toContainText(`Part · ${part.summary.ipn} · Edited just now`);
  await expect(rows.nth(2)).toContainText('Motor case prep');
  // PROC-04: procedures show their number, as parts do.
  await expect(rows.nth(2)).toContainText(/Procedure · P\d{5}A · Edited just now/);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await rows.nth(0).getByRole('link').click();
  await expect(page).toHaveURL(new RegExp(`/w/${ws}/stock/${item.id}$`));

  // Opening a procedure is kept on the server, so a phone and a computer list the same.
  await page.goto(`/p/${proc.body.id}`);
  await expect(page.getByRole('heading', { name: 'Motor case prep' })).toBeVisible();
  await expect.poll(async () => (await api(page, 'GET', `/api/workspaces/${ws}/recent`)).body.opened.map((x: { id: string }) => x.id)).toEqual([proc.body.id]);
});
