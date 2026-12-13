import { expect, test, type Page } from '@playwright/test';

// BOM-06 on a part's page: each part that uses it says how many this part's stock alone would
// make. PART-06: a part with no parameters shows no Parameters section until you edit it.

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

test('bom_06 used in says what the stock is enough for; empty parameters stay hidden', async ({ page }) => {
  await page.goto('/');
  const email = `usedin-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Used in bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'l', parent_id: null, code: 'L', name: 'Launch vehicle' },
      { id: 'l-st', parent_id: 'l', code: 'ST', name: 'Structures' },
    ],
  });
  const screw = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'M4 button screw', category_id: 'l-st', form: 'count', tracking: 'none' })).body.part;
  const fincan = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Fin can', category_id: 'l-st', form: 'count', tracking: 'serial' })).body.part;
  expect((await api(page, 'PUT', inv(`parts/${fincan.id}/revisions/${fincan.revisions[0].id}/bom`), { lines: [{ child_part_id: screw.id, qty: '8' }] })).status).toBe(200);
  expect((await api(page, 'POST', inv('stock'), { part_id: screw.id, qty: '20', location_id: 'root' })).status).toBe(201);

  // The live socket is up (its hello arrived) before stock changes, so the change reaches the page.
  const hello = page.waitForEvent('websocket', (w) => w.url().includes('/inv/ws')).then((w) => w.waitForEvent('framereceived', (f) => String(f.payload).includes('hello')));
  await page.goto(`/w/${ws}/parts/${screw.id}`);
  const row = page.locator('.used-in li').filter({ hasText: 'Fin can' });
  await expect(row).toContainText('Rev A · uses 8');
  await expect(row.getByTestId('enough-for')).toHaveText('Enough for 2');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  // Using stock updates it live.
  await hello;
  const item = (await api(page, 'GET', inv(`parts/${screw.id}/stock`))).body.items[0].item;
  expect((await api(page, 'POST', inv(`stock/${item.id}/use-up`), { qty: '5', reason: 'spares' })).status).toBe(200);
  await expect(row.getByTestId('enough-for')).toHaveText('Enough for 1');

  // No parameters: no section, until editing.
  await expect(page.getByRole('heading', { name: 'Parameters' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Parameters' })).toBeVisible();
  await page.getByRole('button', { name: 'Add parameter' }).click();
  await page.getByLabel('Parameter name').fill('Drive');
  await page.getByRole('textbox', { name: 'Value', exact: true }).fill('Hex');
  await page.getByRole('textbox', { name: 'Unit', exact: true }).focus();
  await page.getByRole('button', { name: 'Done editing' }).click();
  await expect(page.getByRole('heading', { name: 'Parameters' })).toBeVisible();
  await expect(page.locator('dl.kv').filter({ hasText: 'Drive' })).toContainText('Hex');
});
