import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// M17: labels from a part page, a QR short link opening its record, search across workspaces,
// and scan-to-move with typed codes (LBL-01/02/03/04/05).

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

const axe = async (page: Page) => {
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running'));
  const r = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).exclude('.toasts').analyze();
  expect(r.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html.slice(0, 80)).join(' / ')}`)).toEqual([]);
};

test('lbl_02 print a label, open its QR link, find it, and scan to move', async ({ browser }) => {
  const page = await (await browser.newContext({ acceptDownloads: true })).newPage();
  await page.goto('/');
  const email = `labels-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);

  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Label room' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
    ],
  });
  const part = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'Buck converter', category_id: 'e-pw', form: 'count', tracking: 'serial', mpn: 'TPS54331' })).body;
  const item = (await api(page, 'POST', inv('stock'), { part_id: part.part.id, qty: '1', location_id: 'root' })).body.items[0];
  const shelf = (await api(page, 'POST', inv('locations'), { name: 'Shelf B' })).body.location;

  // LBL-02/03: the label dialog from the part page.
  await page.goto(`/w/${ws}/parts/${part.part.id}`);
  await page.getByRole('button', { name: 'More actions' }).click();
  await page.getByRole('menuitem', { name: 'Label…' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('img', { name: /Preview/ })).toBeVisible();
  await axe(page);
  const pdf = page.waitForEvent('download');
  await dialog.getByRole('button', { name: 'PDF' }).click();
  expect((await pdf).suggestedFilename()).toBe(`${part.summary.ipn}_${part.summary.category_code}.pdf`);
  const stl = page.waitForEvent('download');
  await dialog.getByRole('button', { name: 'STL' }).click();
  const file = await (await stl).path();
  expect(file).toBeTruthy();
  await dialog.getByLabel('Label size').selectOption({ label: 'Avery 5160 sheet (30 per page)' });
  const svg = page.waitForEvent('download');
  await dialog.getByRole('button', { name: 'SVG', exact: true }).click();
  expect((await svg).suggestedFilename()).toBe(`${part.summary.ipn}_${part.summary.category_code}.svg`);
  await page.keyboard.press('Escape');

  // LBL-02: an item's label: IPN and serial on lines of their own, no revision line.
  await page.goto(`/w/${ws}/stock/${item.id}`);
  await page.getByRole('button', { name: 'Label', exact: true }).click();
  const itemLabel = page.getByRole('dialog');
  await expect(itemLabel.getByRole('img', { name: /Preview/ })).toBeVisible();
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/28-item-label.jpg`, quality: 80 });
  const itemPdf = page.waitForEvent('download');
  await itemLabel.getByRole('button', { name: 'PDF' }).click();
  expect((await itemPdf).suggestedFilename()).toBe(`${part.summary.ipn}_SN1.pdf`);
  await page.keyboard.press('Escape');

  // LBL-01: the short link opens the record.
  const codes = (await api(page, 'POST', `/api/workspaces/${ws}/qr`, { records: [{ kind: 'part', id: part.part.id }, { kind: 'item', id: item.id }, { kind: 'location', id: shelf.id }] })).body;
  await page.goto(`/q/${codes[0].code}`);
  await expect(page).toHaveURL(new RegExp(`/w/${ws}/parts/${part.part.id}$`));
  await expect(page.getByTestId('ipn')).toHaveText(part.summary.ipn);

  // LBL-05: one search box finds the part by MPN, with its stock.
  await page.goto(`/search?q=TPS54331`);
  await expect(page.getByRole('heading', { name: 'Parts' })).toBeVisible();
  await expect(page.getByRole('link', { name: /Buck converter/ }).first()).toBeVisible();
  await axe(page);

  // LBL-04: scan to move, typing the codes as a camera would read them.
  await page.goto(`/w/${ws}/stock`);
  await page.getByRole('button', { name: 'More actions' }).first().click();
  await page.getByRole('menuitem', { name: 'Scan to move' }).click();
  const scan = page.getByRole('dialog', { name: 'Scan to move' });
  // A phone starts on the camera, with no keyboard over it; with a mouse the code field has
  // focus, so a USB scanner (which types) works straight away.
  if (test.info().project.use.isMobile) await expect(scan.getByLabel('Label code')).not.toBeFocused();
  else await expect(scan.getByLabel('Label code')).toBeFocused();
  const typeCode = async (text: string) => {
    await scan.getByLabel('Label code').fill(text);
    await scan.getByRole('button', { name: 'Go' }).click();
  };
  await typeCode(`${new URL(page.url()).origin}/q/${codes[1].code}`);
  await expect(scan.getByText('Buck converter SN1')).toBeVisible();
  await typeCode(codes[2].code);
  await expect(scan.getByText('Storage › Shelf B')).toBeVisible();
  await scan.getByRole('button', { name: 'Move 1 item' }).click();
  await expect(page.locator('.toasts')).toContainText('Moved 1 item to Storage › Shelf B');
  expect((await api(page, 'GET', inv(`stock/${item.id}`))).body.item.location_id).toBe(shelf.id);
});
