import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// M18: CSV export and import, part bundles between workspaces, and traceability on a stock item
// (TRC-02/03/05/06/07).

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

const TREE = {
  level_widths: [1, 2],
  categories: [
    { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
    { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
  ],
};

test('trc_06 import a CSV, export it, bundle a part to another workspace, and trace stock', async ({ browser }) => {
  const page = await (await browser.newContext({ acceptDownloads: true })).newPage();
  await page.goto('/');
  const email = `exchange-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Shop' })).body.id as string;
  const inv = (w: string, p: string) => `/api/workspaces/${w}/inv/${p}`;
  await api(page, 'PUT', inv(ws, 'tree'), TREE);
  await api(page, 'POST', inv(ws, 'locations'), { name: 'Shelf B' });

  // TRC-06: a spreadsheet, mapped by its headings; a bad row first, then a good file.
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'More actions' }).click();
  await page.getByRole('menuitem', { name: 'Import from CSV…' }).click();
  const dialog = page.getByRole('dialog', { name: 'Import parts and stock from CSV' });
  const file = (text: string) => ({ name: 'parts.csv', mimeType: 'text/csv', buffer: Buffer.from(text) });
  await dialog.getByLabel('CSV file').setInputFiles(file('Name,MPN,Category,Quantity,Location,Price\nBuck converter,TPS54331,Power,ten,Shelf B,3.10\n'));
  await dialog.getByRole('button', { name: 'Check rows' }).click();
  await expect(dialog.getByRole('alert')).toContainText('Row 2: quantity "ten" isn\'t a positive number');
  await dialog.getByLabel('CSV file').setInputFiles(file('Name,MPN,Category,Quantity,Location,Price\nBuck converter,TPS54331,Power,4,Shelf B,3.10\nM3 nut,DIN934-M3,Power,100,Storage,0.02\n'));
  await expect(dialog.getByLabel('Column for Opening quantity')).toHaveValue('3');
  await dialog.getByRole('button', { name: 'Check rows' }).click();
  await expect(dialog.getByRole('status')).toContainText('Every row checks out: 2 new parts, 2 with stock');
  await axe(page);
  await dialog.getByRole('button', { name: 'Import 2 rows' }).click();
  await expect(page.locator('.toasts')).toContainText('Imported: 2 new parts, 2 stock entries.');
  await expect(page.getByRole('link', { name: /Buck converter/ })).toBeVisible();

  // TRC-05: the list as CSV.
  await page.getByRole('button', { name: 'More actions' }).click();
  const csv = page.waitForEvent('download');
  await page.getByRole('menuitem', { name: 'Export this list as CSV' }).click();
  const csvFile = await csv;
  expect(csvFile.suggestedFilename()).toBe('parts.csv');

  // TRC-07: bundle a designed part with its BOM into another workspace.
  const parts = (await api(page, 'GET', inv(ws, 'parts'))).body;
  const buck = parts.find((p: any) => p.name === 'Buck converter');
  const board = (await api(page, 'POST', inv(ws, 'parts'), { kind: 'designed', name: 'Power board', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body.part;
  await api(page, 'PUT', inv(ws, `parts/${board.id}/revisions/${board.revisions[0].id}/bom`), { lines: [{ child_part_id: buck.id, qty: '1', ref_des: 'U1' }] });
  await page.goto(`/w/${ws}/parts/${board.id}`);
  await page.getByRole('button', { name: 'More actions' }).click();
  await page.getByRole('menuitem', { name: 'Export as a bundle…' }).click();
  const bundleDialog = page.getByRole('dialog', { name: 'Export as a bundle' });
  await expect(bundleDialog.getByLabel('Include every part in its BOM, all the way down')).toBeChecked();
  const dl = page.waitForEvent('download');
  await bundleDialog.getByRole('button', { name: 'Download bundle' }).click();
  const zip = await dl;
  expect(zip.suggestedFilename()).toMatch(/^S\d\dEPW_00003_A-bundle\.zip$/);
  const zipPath = test.info().outputPath('bundle.zip');
  await zip.saveAs(zipPath);

  const other = (await api(page, 'POST', '/api/workspaces', { name: 'Other team' })).body.id as string;
  await api(page, 'PUT', inv(other, 'tree'), TREE);
  await page.goto(`/w/${other}/parts`);
  await page.getByRole('button', { name: 'More actions' }).click();
  await page.getByRole('menuitem', { name: 'Import a part bundle…' }).click();
  const imp = page.getByRole('dialog', { name: 'Import a part bundle' });
  await imp.getByLabel('Bundle (.zip)').setInputFiles(zipPath);
  await expect(imp.getByText('From Shop: 2 parts.', { exact: false })).toBeVisible();
  // Same category names here, so each is suggested.
  await expect(imp.getByLabel(/Category here/).first()).toHaveValue('e-pw');
  await axe(page);
  await imp.getByRole('button', { name: 'Import' }).click();
  await expect(page).toHaveURL(new RegExp(`/w/${other}/parts/`));
  await expect(page.getByText(/imported from S\d\dEPW_00003_A in Shop/)).toBeVisible();

  // TRC-02/03 on a stock item page.
  const nut = parts.find((p: any) => p.name === 'M3 nut');
  const item = (await api(page, 'GET', inv(ws, `parts/${nut.id}/stock`))).body.items[0].item;
  await page.goto(`/w/${ws}/stock/${item.id}`);
  await page.getByText('What went into it').click();
  await expect(page.getByText('It wasn’t made by a run here, and nothing is installed in it.')).toBeVisible();
  await page.getByText('Where it went').click();
  await expect(page.getByText('It hasn’t been used in a run or installed in anything.')).toBeVisible();
  await axe(page);
});
