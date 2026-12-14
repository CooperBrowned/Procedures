import { expect, test, type Page } from '@playwright/test';

// §30 RAW-12: a raw piece is filed in a category (its part's, unless moved) and can be reserved
// for the parts filed there: chosen when adding, changed on the piece's page, tagged in lists.

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

const noSideScroll = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1);
const shot = async (page: Page, name: string, fullPage = false) => {
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/${name}.jpg`, type: 'jpeg', quality: 70, fullPage });
};

test('raw_12 pieces filed in a category and reserved for its parts', async ({ page }) => {
  await page.goto('/');
  const email = `rawfile-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Machine shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'r', parent_id: null, code: 'R', name: 'Raw stock' },
      { id: 'r-al', parent_id: 'r', code: 'AL', name: 'Aluminium' },
      { id: 'm', parent_id: null, code: 'M', name: 'Mechanical' },
      { id: 'm-fn', parent_id: 'm', code: 'FN', name: 'Fins' },
      { id: 'm-nc', parent_id: 'm', code: 'NC', name: 'Nose cone' },
    ],
  });
  const rod = (await api(page, 'POST', inv('parts'), { kind: 'raw', name: '6061 round', category_id: 'r-al', form: 'count', tracking: 'lot', shape: 'round' })).body.part;

  // Add two bars, reserved for Fins.
  await page.goto(`/w/${ws}/parts/${rod.id}`);
  await page.getByRole('button', { name: 'Add stock' }).click();
  const add = page.getByRole('dialog');
  const size = add.getByRole('group', { name: 'Size of each piece', exact: true });
  await size.getByLabel('Length').fill('36');
  await size.getByLabel('Diameter').fill('1');
  const filed = add.getByRole('group', { name: 'Filed under' });
  // RAW-13: pieces start filed where the material's pieces go (here, where it was created).
  await expect(filed.getByLabel('Filed under', { exact: true })).toHaveValue('r');
  await filed.getByLabel('Filed under', { exact: true }).selectOption('m');
  await filed.getByLabel('Filed under, level 2').selectOption('m-fn');
  await add.getByLabel('Reserved for parts in this category').check();
  await expect(add).toContainText('Only parts filed here, or under here, can use it.');
  await add.getByLabel('Pieces').fill('2');
  // STK-17: a name of its own.
  await add.getByLabel(/^Name/).fill('Fin stock');
  await shot(page, '18-add-stock-reserved');
  expect(await noSideScroll(page)).toBe(true);
  await add.getByRole('button', { name: 'Add stock' }).click();
  await add.getByRole('button', { name: 'Open item' }).click();
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('6061 round LT1 · Fin stock');
  await expect(page.getByTestId('item-filed')).toContainText('Mechanical › Fins');
  await expect(page.getByTestId('item-filed')).toContainText('Reserved');
  await shot(page, '19-piece-reserved', true);

  // Change it: the whole of Mechanical, still reserved; the history says who.
  await page.getByTestId('item-filed').getByRole('button', { name: 'Change' }).click();
  const dlg = page.getByRole('dialog');
  await expect(dlg.getByLabel('Reserved for parts in this category')).toBeChecked();
  await dlg.getByLabel('Filed under, level 2').selectOption('');
  await shot(page, '20-refile-dialog');
  await dlg.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByTestId('item-filed')).toHaveText(/^Mechanical\s*Reserved/);
  await expect(page.getByText('Filed under', { exact: true }).last()).toBeVisible();

  // The part's piece list tags it.
  await page.goto(`/w/${ws}/parts/${rod.id}`);
  await expect(page.getByTestId('piece-reserved')).toHaveText('Reserved: Mechanical');
  await expect(page.getByTestId('item-name')).toHaveText('Fin stock');
  expect(await noSideScroll(page)).toBe(true);

  // A part filed elsewhere can't use the reserved bars, but "Can we build it?" says they're
  // there and what they'd make, so the stock doesn't seem to vanish.
  const bracket = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Bracket', category_id: 'r-al', form: 'count', tracking: 'serial' })).body.part;
  const bom = await api(page, 'PUT', inv(`parts/${bracket.id}/revisions/${bracket.revisions[0].id}/bom`), { lines: [{ child_part_id: rod.id, qty: '1', blank: { shape: 'round', l: '100', d: '25' } }] });
  expect(bom.status).toBe(200);
  await page.goto(`/w/${ws}/parts/${bracket.id}`);
  await page.getByText('Can we build it?').click();
  await expect(page.getByTestId('max-buildable')).toContainText('0 can be built');
  await expect(page.getByTestId('max-with-reserved')).toContainText(/\d+ could be built using stock reserved for other categories/);
  await expect(page.getByTestId('check-reserved')).toContainText(/\+\d+ reserved for Mechanical/);
  await shot(page, '20-build-check-reserved', true);
  expect(await noSideScroll(page)).toBe(true);
});
