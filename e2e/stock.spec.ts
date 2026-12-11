import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// M15: add stock from a part page, use some of it from the item page, see the history, find it
// in a location, watch it go low, and check a build (STK-01/05/08/12/14, BOM-06).

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

// Toasts fade in, so a check that lands mid-animation sees half-transparent text; they're
// not what this spec checks.
const axe = (page: Page) =>
  new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'])
    .exclude('.toasts')
    .analyze()
    .then((r) => expect(r.violations.map((v) => v.id)).toEqual([]));

test('stk_08 add, use, move and check stock in the browser', async ({ browser }) => {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/');
  const email = `stock-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);

  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Stock room' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
    ],
  });
  const cells = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: '18650 cell', category_id: 'e-pw', form: 'count', tracking: 'lot' })).body.part;
  await api(page, 'PATCH', inv(`parts/${cells.id}`), { field: 'min_qty', value: '10' });
  const shelf = (await api(page, 'POST', inv('locations'), { name: 'Battery cabinet' })).body.location;
  const pack = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Battery pack', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body.part;
  await api(page, 'PUT', inv(`parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), { lines: [{ child_part_id: cells.id, qty: '4' }] });

  // Add 24 cells for $96 from the part page.
  await page.goto(`/w/${ws}/parts/${cells.id}`);
  await expect(page.getByRole('heading', { name: 'Stock', exact: true })).toBeVisible();
  await expect(page.getByTestId('available')).toHaveText('0');
  await page.getByRole('button', { name: 'Add stock' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByText('This becomes lot L0001.')).toBeVisible();
  await dialog.getByLabel('Quantity').fill('24');
  await dialog.getByLabel('Total paid (USD)').fill('96');
  await dialog.getByLabel('Location').selectOption({ label: 'Storage › Battery cabinet' });
  await axe(page);
  await dialog.getByRole('button', { name: 'Add stock' }).click();
  await expect(page.getByTestId('available')).toHaveText('24');
  await expect(page.locator('.stock-summary')).toContainText('$96.00');

  // Use 16 from the item page: asking for 30 is refused with the shortfall.
  await page.getByRole('link', { name: /L0001/ }).click();
  await expect(page.getByRole('heading', { name: '18650 cell L0001' })).toBeVisible();
  await page.getByRole('button', { name: 'More actions' }).click();
  await page.getByRole('menuitem', { name: 'Use up…' }).click();
  const use = page.getByRole('dialog');
  await use.getByLabel('How much was used').fill('30');
  await use.getByLabel('Reason').fill('Pack build');
  await use.getByRole('button', { name: 'Use up' }).click();
  await expect(use.getByRole('alert')).toContainText('24 available, 30 needed');
  await use.getByLabel('How much was used').fill('16');
  await use.getByRole('button', { name: 'Use up' }).click();
  await expect(page.getByTestId('item-qty')).toHaveText('8');
  await expect(page.locator('.stock-history')).toContainText('Used up');
  await expect(page.locator('.stock-history')).toContainText('24 → 8');
  await axe(page);

  // Move it back to Storage.
  await page.getByRole('button', { name: 'Move', exact: true }).click();
  await page.getByRole('dialog').getByLabel('Move to').selectOption({ label: 'Storage' });
  await page.getByRole('dialog').getByRole('button', { name: 'Move' }).click();
  await expect(page.locator('.kv')).toContainText('Storage');

  // It's low now (8 ≤ 10).
  await page.getByRole('link', { name: 'Low stock' }).click();
  await expect(page.getByRole('list', { name: 'Low stock' })).toContainText('18650 cell');
  await axe(page);

  // The location tree shows it in Storage.
  await page.getByRole('link', { name: 'Locations' }).click();
  await expect(page.getByRole('list', { name: 'Stock here' })).toContainText('18650 cell');
  await axe(page);

  // Build check: 8 cells, 4 per pack → 2 packs; 3 are short by 4.
  await page.goto(`/w/${ws}/parts/${pack.id}`);
  await page.getByText('Can we build it?').click();
  await page.getByLabel('How many to build').fill('3');
  await expect(page.getByTestId('max-buildable')).toContainText('2 can be built');
  await expect(page.locator('.short-row')).toContainText('18650 cell');
});
