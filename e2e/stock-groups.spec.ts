import { expect, test, type Page } from '@playwright/test';

// STK-16: the stock list has one row per part revision with its total and runout date; a row
// of several items opens its serials or lots, with the list's filters kept; the item page says
// when its revision runs out.

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

test('stk_16 stock rows per part revision, opened into lots, with a runout date', async ({ page }) => {
  await page.goto('/');
  const email = `groups-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Groups bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'm', parent_id: null, code: 'M', name: 'Materials' },
      { id: 'm-rs', parent_id: 'm', code: 'RS', name: 'Resins' },
    ],
  });
  const shelf = (await api(page, 'POST', inv('locations'), { name: 'Shelf A' })).body.location;
  const resin = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'Laminating epoxy', category_id: 'm-rs', form: 'count', tracking: 'lot' })).body;
  const [l1] = (await api(page, 'POST', inv('stock'), { part_id: resin.part.id, qty: '500', location_id: shelf.id })).body.items;
  const [l2] = (await api(page, 'POST', inv('stock'), { part_id: resin.part.id, qty: '300', location_id: 'root' })).body.items;
  const cup = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'Mixing cup', category_id: 'm-rs', form: 'count', tracking: 'none' })).body;
  const [c1] = (await api(page, 'POST', inv('stock'), { part_id: cup.part.id, qty: '40', location_id: shelf.id })).body.items;
  for (const qty of ['50', '50']) expect((await api(page, 'POST', inv(`stock/${l1.id}/use-up`), { qty, reason: 'layup' })).status).toBe(200);
  expect((await api(page, 'POST', inv(`stock/${l2.id}/adjust`), { qty: '280', reason: 'Cycle count' })).status).toBe(200);

  await page.goto(`/w/${ws}/stock?sort=part`);
  const list = page.getByRole('list', { name: 'Stock' });
  const rows = list.locator('li');
  await expect(rows).toHaveCount(2);
  await expect(rows.nth(0)).toContainText('Laminating epoxy');
  await expect(rows.nth(0)).toContainText('680');
  await expect(rows.nth(0)).toContainText('2 lots: LT1, LT2');
  await expect(rows.nth(0)).toContainText('2 places');
  await expect(rows.nth(0)).toContainText(/runs out ~/);
  await expect(rows.nth(1)).toContainText('Mixing cup');
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

  // A row of one item opens the item.
  await expect(rows.nth(1).getByRole('link')).toHaveAttribute('href', `/w/${ws}/stock/${c1.id}`);

  // Filtered to Shelf A, the epoxy row is one lot, and opening it keeps the filter.
  await page.getByText('Filters').click();
  await page.getByLabel('Location').selectOption(shelf.id);
  await expect(rows.nth(0)).toContainText('LT1');
  await expect(rows.nth(0)).not.toContainText('LT2');
  // Only one item matches now, so the row opens it; clear the filter for the list.
  await page.getByLabel('Location').selectOption('');
  await page.keyboard.press('Escape');
  await expect(rows.nth(0)).toContainText('LT2');
  await rows.nth(0).getByRole('link').click();
  await expect(page).toHaveURL(new RegExp(`/w/${ws}/stock/part/${resin.part.id}`));
  await expect(page.getByRole('heading', { name: 'Laminating epoxy' })).toBeVisible();
  await expect(page.getByTestId('available')).toHaveText('680');
  await expect(page.getByTestId('runout')).toContainText(/Runs out around .* from 2 uses and 1 stocktake over 1 day/);
  const lots = page.getByRole('list', { name: 'Lots' }).locator('li');
  await expect(lots).toHaveCount(2);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);

  // Opened from a search, only the matches, with Show all.
  await page.goto(`/w/${ws}/stock?q=LT2&sort=part`);
  await expect(rows).toHaveCount(1);
  await expect(rows.nth(0).getByRole('link')).toHaveAttribute('href', `/w/${ws}/stock/${l2.id}`);
  await page.goto(`/w/${ws}/stock/part/${resin.part.id}?q=LT`);
  await expect(page.getByText(/Only what matches the stock list’s filters/)).toBeVisible();
  await page.getByRole('button', { name: 'Show all' }).click();
  await expect(page).toHaveURL(new RegExp(`/w/${ws}/stock/part/${resin.part.id}$`));

  // The item page says when its revision runs out, with a link to all of it.
  await page.goto(`/w/${ws}/stock/${l1.id}`);
  await expect(page.getByTestId('runout')).toContainText(/Runs out around/);
  await page.getByTestId('runout').getByRole('link', { name: 'all stock' }).click();
  await expect(page).toHaveURL(new RegExp(`/w/${ws}/stock/part/${resin.part.id}$`));
});
