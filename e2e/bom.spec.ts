import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// M14: build a BOM in the browser — add parts with the picker, enter a quantity in another
// unit, see the roll-up, import a KiCad BOM, and find the CSV downloads (BOM-01/05/07/08).

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

test('bom_01 a BOM built in the browser, with roll-ups and a KiCad import', async ({ browser }) => {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/');
  const email = `bom-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Bo' }) })).status, email)).toBe(200);

  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Rocket shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  const tree = await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'l', parent_id: null, code: 'L', name: 'Launch vehicle' },
      { id: 'l-st', parent_id: 'l', code: 'ST', name: 'Structures' },
      { id: 'e', parent_id: null, code: 'E', name: 'Electronics' },
      { id: 'e-pa', parent_id: 'e', code: 'PA', name: 'Passives' },
    ],
  });
  expect(tree.status).toBe(200);
  const screw = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'M4 button screw', category_id: 'l-st', form: 'count', tracking: 'none' })).body.part;
  await api(page, 'PATCH', inv(`parts/${screw.id}`), { field: 'est_price', value: '0.30' });
  await api(page, 'PATCH', inv(`parts/${screw.id}`), { field: 'factors', value: { unit_mass: '2' } });
  // RAW-15: a liquid raw material is measured in grams and priced per gram.
  const epoxy = (await api(page, 'POST', inv('parts'), { kind: 'raw', name: 'Laminating epoxy', category_id: 'l-st', form: 'liquid', tracking: 'lot' })).body.part;
  await api(page, 'PATCH', inv(`parts/${epoxy.id}`), { field: 'est_price', value: '0.08' });
  const fincan = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Fin can', category_id: 'l-st', form: 'count', tracking: 'serial' })).body.part;

  await page.goto(`/w/${ws}/parts/${fincan.id}`);
  await expect(page.getByRole('heading', { name: 'Bill of materials' })).toBeVisible();
  await page.getByRole('button', { name: 'Edit', exact: true }).click();

  // Add the screw with the picker (typing part of an IPN-less name), then the epoxy.
  const picker = page.getByRole('combobox', { name: 'Add a part to the BOM' });
  await picker.fill('button screw');
  await page.getByRole('option', { name: /M4 button screw/ }).click();
  await expect(page.getByRole('region', { name: 'Bill of materials' }).getByRole('link', { name: /M4 button screw/ })).toBeVisible();
  await page.getByLabel('Quantity of M4 button screw').fill('8');
  await page.getByLabel('Quantity of M4 button screw').press('Enter');
  await picker.fill('epoxy');
  await page.keyboard.press('Enter');
  const epoxyQty = page.getByLabel('Quantity of Laminating epoxy');
  await expect(epoxyQty).toHaveValue('1 g');
  await epoxyQty.fill('0.25 kg');
  await epoxyQty.press('Tab');
  await expect(epoxyQty).toHaveValue('250 g');

  // Roll-up: 8 × $0.30 + 250 g × $0.08 = $22.40, and 8 × 2 g + 250 g = 266 g.
  const foot = page.locator('.bom-table tfoot');
  await expect(foot).toContainText('$22.40');
  await expect(foot).toContainText('266 g');
  // Downloads and the KiCad import live in the BOM's ⋯ menu, not on the page.
  await expect(page.getByText('CSV (indented)')).toHaveCount(0);
  await page.getByRole('button', { name: 'More BOM actions' }).click();
  await expect(page.getByRole('menuitem', { name: 'Download CSV (indented)' })).toBeVisible();
  await page.keyboard.press('Escape');
  await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze().then((r) => expect(r.violations.map((v) => v.id)).toEqual([]));

  // KiCad import: two new resistor/capacitor parts go into Electronics › Passives.
  await page.getByRole('button', { name: 'More BOM actions' }).click();
  await page.getByRole('menuitem', { name: 'Import from KiCad…' }).click();
  const dlg = page.getByRole('dialog', { name: 'Import a KiCad BOM' });
  const csv = ['"Reference","Value","Footprint","Qty"', '"R1,R2","10k","Resistor_SMD:R0603","2"', '"C1","1u","Capacitor_SMD:C0603","1"'].join('\n');
  await dlg.getByLabel('BOM file (CSV)').setInputFiles({ name: 'board-bom.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) });
  await expect(dlg.getByText('2 new catalogue parts will be created.')).toBeVisible();
  await dlg.getByRole('combobox', { name: 'Category for new parts', exact: true }).selectOption({ label: 'E · Electronics' });
  await dlg.getByRole('combobox', { name: 'Category for new parts, level 2' }).selectOption({ label: 'PA · Passives' });
  await dlg.getByRole('button', { name: 'Import 2 lines' }).click();
  await expect(dlg).toBeHidden();
  await expect(page.getByRole('region', { name: 'Bill of materials' }).getByRole('link', { name: /10k R0603/ })).toBeVisible();
  await expect(page.getByLabel('Reference designators for 10k R0603')).toHaveValue('R1, R2');
  await expect(page.locator('.bom-table tbody tr')).toHaveCount(4);
});

test('part revisions: the newest shows, older ones are in the menu; old numbers are read-only', async ({ browser }) => {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/');
  const email = `rev-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Re' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Rev shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), { level_widths: [1], categories: [{ id: 's', parent_id: null, code: 'S', name: 'Solids' }] });
  const grain = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Grain', category_id: 's', form: 'count', tracking: 'none' })).body.part;
  await api(page, 'POST', inv(`parts/${grain.id}/revisions/${grain.revisions[0].id}/lock`));
  const b = (await api(page, 'POST', inv(`parts/${grain.id}/revisions`), {})).body.part.revisions[1];
  const set = await api(page, 'PATCH', inv(`parts/${grain.id}`), {
    field: 'former_ipns',
    value: [{ ipn: '27_152001_A', revision_id: grain.revisions[0].id }, { ipn: '27_152001_B', revision_id: b.id }],
  });
  expect(set.status).toBe(200);

  await page.goto(`/w/${ws}/parts/${grain.id}`);
  const menu = page.getByLabel('Revision', { exact: true });
  await expect(menu).toHaveValue('B');
  await expect(page.getByRole('button', { name: 'Rev A' })).toHaveCount(0);
  await expect(page.getByTestId('ipn')).toHaveText(b.ipn);
  await expect(page.getByText(grain.revisions[0].ipn)).toHaveCount(0);
  // The old number is in the header, for this revision only, and not among the editable parameters.
  await expect(page.locator('.page-meta')).toContainText('was 27_152001_B');
  await expect(page.locator('.page-meta')).not.toContainText('27_152001_A');
  await expect(page.locator('[data-section="sec-params"], .kv').filter({ hasText: '27_152001' })).toHaveCount(0);
  await menu.selectOption('A');
  await expect(page.locator('.page-meta')).toContainText('was 27_152001_A');
  // Search finds a part by its old number.
  expect((await api(page, 'GET', inv('parts?q=27_152001_b'))).body.map((p: { id: string }) => p.id)).toEqual([grain.id]);
});
