import { expect, test, type Page } from '@playwright/test';

// IPN-01: a part number is the kind, the number and the revision (S_00001_A); its category is
// written beside it (· 27LAV) and can change without the number changing, with new labels offered.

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

test('ipn_01 a part moves category and keeps its number', async ({ page }) => {
  await page.goto('/');
  const email = `pcat-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Rocket shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'l', parent_id: null, code: 'L', name: 'Launch vehicle' },
      { id: 'l-av', parent_id: 'l', code: 'AV', name: 'Avionics' },
      { id: 'c', parent_id: null, code: 'C', name: 'Composites' },
      { id: 'c-as', parent_id: 'c', code: 'AS', name: 'Aerostructures' },
    ],
  });
  const yy = String((await api(page, 'GET', inv('tree'))).body.tree.year).padStart(2, '0');
  const fin = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'Fin blank', category_id: 'l-av', form: 'count', tracking: 'lot' })).body.part;
  await api(page, 'POST', inv('stock'), { part_id: fin.id, qty: '4', location_id: 'root' });

  // The number, with its category beside it, on the page and in the list.
  await page.goto(`/w/${ws}/parts/${fin.id}`);
  await expect(page.getByTestId('ipn')).toHaveText('C_00001');
  await expect(page.getByTestId('part-category')).toHaveText(`· ${yy}LAV`);
  await page.goto(`/w/${ws}/parts?q=fin`);
  await expect(page.getByRole('link', { name: /Fin blank/ }).getByTestId('part-category')).toHaveText(`· ${yy}LAV`);

  // Move it: the number stays, the category changes, and new labels are offered.
  await page.goto(`/w/${ws}/parts/${fin.id}`);
  await page.getByRole('button', { name: 'More actions' }).first().click();
  await page.getByRole('menuitem', { name: 'Change category…' }).click();
  const dlg = page.getByRole('dialog', { name: 'Change category' });
  await expect(dlg).toContainText(`C_00001 keeps its number; ${yy}LAV beside it changes.`);
  await dlg.getByRole('combobox', { name: 'Category', exact: true }).selectOption({ label: 'C · Composites' });
  await dlg.getByRole('combobox', { name: 'Category, level 2' }).selectOption({ label: 'AS · Aerostructures' });
  await shot(page, '26-change-category');
  expect(await noSideScroll(page)).toBe(true);
  await dlg.getByRole('button', { name: 'Move' }).click();
  await expect(dlg.getByTestId('moved')).toContainText(`C_00001 · ${yy}CAS is now in Composites › Aerostructures.`);
  await expect(dlg.getByTestId('moved')).toContainText(`Labels already printed say ${yy}LAV. Print new ones for the part and its 1 stock item`);
  await shot(page, '27-moved-reprint');
  await dlg.getByRole('button', { name: 'Print new labels' }).click();
  const labels = page.getByRole('dialog', { name: 'New labels: Fin blank' });
  await labels.getByLabel('Label size').selectOption({ label: 'Avery 5160 sheet (30 per page)' });
  await expect(labels).toContainText('2 labels on 1 sheet(s).');
  await page.keyboard.press('Escape');
  await expect(page.getByTestId('ipn')).toHaveText('C_00001');
  await expect(page.getByTestId('part-category')).toHaveText(`· ${yy}CAS`);

  // The history says so, and the stock item shows where it's filed now.
  await page.getByRole('button', { name: 'More actions' }).first().click();
  await page.getByRole('menuitem', { name: 'History' }).click();
  await expect(page.getByRole('dialog')).toContainText(`Moved from ${yy}LAV to ${yy}CAS`);
  await page.keyboard.press('Escape');
  const item = (await api(page, 'GET', inv(`stock?part=${fin.id}`))).body[0];
  await page.goto(`/w/${ws}/stock/${item.item.id}`);
  await expect(page.getByTestId('item-code')).toHaveText(`C_00001 · ${yy}CAS · LT1`);
});
