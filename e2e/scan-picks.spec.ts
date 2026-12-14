import { expect, test, type Page } from '@playwright/test';

// MAKE-04: scan a stock label to record exactly which piece went in, at a raw-material part
// check (in blanks) and on the completion screen. IPN-01: a recipe gets the recipe letter, R.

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

async function setup(page: Page, who: string) {
  await page.goto('/');
  const email = `${who}-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Machine shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'm', parent_id: null, code: 'M', name: 'Mechanical' },
      { id: 'm-st', parent_id: 'm', code: 'ST', name: 'Structures' },
    ],
  });
  const filed = { year: (await api(page, 'GET', inv('tree'))).body.tree.year as number, category_id: 'm-st', reserved: false };
  return { ws, inv, filed };
}

test('make_04 scanning pieces at the part check and on the completion screen', async ({ page }) => {
  const { ws, inv, filed } = await setup(page, 'scanpick');
  const rod = (await api(page, 'POST', inv('parts'), { kind: 'raw', name: '6061 round', category_id: 'm-st', form: 'count', tracking: 'lot', shape: 'round' })).body.part;
  // A bar (LT1), an offcut (LT2) the plan would take first, and a block of another part.
  const bar = (await api(page, 'POST', inv('stock'), { part_id: rod.id, qty: '1', location_id: 'root', filed, size: { shape: 'round', l: '914.4', d: '25.4' } })).body.items[0];
  const off = (await api(page, 'POST', inv('stock'), { part_id: rod.id, qty: '1', location_id: 'root', filed, size: { shape: 'round', l: '250', d: '25.4' } })).body.items[0];
  const screw = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'M3 screw', category_id: 'm-st', form: 'count', tracking: 'lot' })).body.part;
  const box = (await api(page, 'POST', inv('stock'), { part_id: screw.id, qty: '50', location_id: 'root' })).body.items[0];
  const codes = (await api(page, 'POST', `/api/workspaces/${ws}/qr`, { records: [bar, off, box].map((i) => ({ kind: 'item', id: i.id })) })).body.map((c: { code: string }) => c.code);
  const fin = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Fin', category_id: 'm-st', form: 'count', tracking: 'serial' })).body.part;
  await api(page, 'PUT', inv(`parts/${fin.id}/revisions/${fin.revisions[0].id}/bom`), { lines: [{ child_part_id: rod.id, qty: '2', blank: { shape: 'round', l: '100', d: '25' } }] });
  await api(page, 'POST', inv(`parts/${fin.id}/revisions/${fin.revisions[0].id}/lock`));

  // A procedure that makes a fin, with a part check for the rod.
  const proc = (await api(page, 'POST', '/api/procedures', { title: 'Make a fin', workspace_id: ws })).body.id as string;
  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByText('Parts', { exact: true }).click();
  await page.getByLabel('Add something it makes').fill('Fin');
  await page.getByRole('option', { name: /Fin/ }).click();
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.keyboard.type('Cut the blanks');
  await page.getByLabel('Add a verification').first().selectOption({ label: 'Part used' });
  await page.keyboard.type('Bar cut');
  await page.getByLabel('Stock picked for').selectOption(rod.id);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  const confirm = page.getByRole('dialog');
  await confirm.getByLabel('I understand Rev A can never be edited again').check();
  await confirm.getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(page.getByText('Locked', { exact: true }).first()).toBeVisible();
  await page.getByRole('button', { name: 'Start run' }).first().click();
  await page.getByRole('dialog').getByRole('button', { name: 'Start run' }).click();
  await expect(page).toHaveURL(/\/r\//);

  // The part check asks in blanks; scanning the bar picks it with the 2 blanks still to cut.
  const check = page.locator('.part-check');
  await expect(check).toContainText('6061 round, 2 blanks planned · blank Ø 0.984 × 3.937 in');
  await check.getByRole('button', { name: 'Scan' }).click();
  let scan = page.getByRole('dialog', { name: 'Scan: Bar cut' });
  await scan.getByLabel('Label code').fill(`${new URL(page.url()).origin}/q/${codes[0]}`);
  await scan.getByRole('button', { name: 'Go' }).click();
  await expect(check.getByLabel('Stock used for Bar cut')).toHaveValue(bar.id);
  await expect(check.getByLabel('How many blanks')).toHaveValue('2');
  await shot(page, '21-part-check-raw-scanned');
  expect(await noSideScroll(page)).toBe(true);
  await check.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(check).toContainText('LT1 × 2 blanks');
  // A label of something else is refused there.
  await check.getByRole('button', { name: 'Scan' }).click();
  scan = page.getByRole('dialog', { name: 'Scan: Bar cut' });
  await scan.getByLabel('Label code').fill(codes[2]);
  await scan.getByRole('button', { name: 'Go' }).click();
  await expect(check.getByRole('alert')).toHaveText('That stock item isn’t available for this part check.');
  const bar2 = page.getByRole('toolbar', { name: 'Step actions' });
  await bar2.getByRole('button', { name: 'Complete', exact: true }).click();

  // The completion screen starts from the part check, not its own plan (which takes the offcut).
  await bar2.getByRole('button', { name: 'Complete run' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByText('from the part check')).toBeVisible();
  await expect(dialog.getByRole('combobox', { name: 'Stock item for 6061 round' })).toHaveValue(bar.id);
  await expect(dialog.getByLabel('Blanks cut from this piece of 6061 round')).toHaveValue('2');
  // Scanning here: the offcut is added as another line, the screw box is refused.
  await dialog.getByRole('button', { name: 'Scan a label' }).click();
  await dialog.getByLabel('Label code').fill(codes[2]);
  await dialog.getByRole('button', { name: 'Go' }).click();
  await expect(dialog.getByTestId('cm-scan-note')).toContainText('isn’t one this run can use');
  await dialog.getByRole('button', { name: 'Scan a label' }).click();
  await dialog.getByLabel('Label code').fill(codes[1]);
  await dialog.getByRole('button', { name: 'Go' }).click();
  await expect(dialog.getByTestId('cm-scan-note')).toHaveText('LT2 added to 6061 round.');
  await expect(dialog.getByRole('combobox', { name: 'Stock item for 6061 round' })).toHaveCount(2);
  await expect(dialog.getByRole('combobox', { name: 'Stock item for 6061 round' }).nth(1)).toHaveValue(off.id);
  await shot(page, '22-complete-scanned');
  expect(await dialog.evaluate((d) => [...d.querySelectorAll('*')].every((el) => el.getBoundingClientRect().right <= d.getBoundingClientRect().right + 1))).toBe(true);
  // Only the bar was meant: take the scanned line out again and complete.
  await dialog.getByRole('button', { name: 'Remove this 6061 round line' }).nth(1).click();
  await dialog.getByRole('button', { name: 'Complete run' }).click();
  await expect(page.getByRole('status').filter({ hasText: /Completed by .* read-only/ })).toBeVisible();
  const after = (await api(page, 'GET', inv(`stock/${off.id}`))).body.item;
  expect(after.size.l).toBe('250');
});

test('ipn_01 a recipe is numbered with the recipe letter, a material is M_', async ({ page }) => {
  const { ws } = await setup(page, 'mixnum');
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  const dlg = page.getByRole('dialog');
  await dlg.getByRole('button', { name: 'Designed' }).click();
  await dlg.getByLabel('Name').fill('Epoxy mix');
  await dlg.getByRole('combobox', { name: 'Category', exact: true }).selectOption({ label: 'M · Mechanical' });
  await dlg.getByRole('combobox', { name: 'Category, level 2' }).selectOption({ label: 'ST · Structures' });
  await expect(dlg.getByText(/Will be S_00001_A · \d\dMST$/)).toBeVisible();
  // PART-02: a designed part is counted: no unit to choose, and tracking is offered.
  await expect(dlg.getByRole('group', { name: 'Unit form' })).toHaveCount(0);
  await expect(dlg.getByText(/^Tracking:/)).toBeVisible();
  await shot(page, '23-new-designed-part');
  // PART-03: a recipe is its own kind: measured (liquid to start with), never tracked.
  await dlg.getByRole('button', { name: 'Recipe', exact: true }).click();
  await expect(dlg.getByText(/Will be R_00001_A · \d\dMST$/)).toBeVisible();
  await expect(dlg.getByRole('group', { name: 'Unit form' }).getByRole('button', { name: /Liquid/ })).toHaveAttribute('aria-pressed', 'true');
  await expect(dlg.getByText(/^Tracking:/)).toHaveCount(0);
  await expect(dlg).toContainText('Never stocked.');
  await shot(page, '23-new-recipe-number');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByRole('heading', { name: 'Epoxy mix' })).toBeVisible();
  await expect(page.getByTestId('ipn')).toHaveText('R_00001_A');
  await expect(page.getByTestId('part-category')).toBeVisible();
  await expect(page.locator('.tag', { hasText: /^Recipe$/ })).toBeVisible();
  await expect(page.locator('.tag', { hasText: /^Designed$/ })).toHaveCount(0);
  // The parts list filters recipes as a kind.
  await page.goto(`/w/${ws}/parts?kind=recipe`);
  await expect(page.getByRole('link', { name: /Epoxy mix/ }).first()).toBeVisible();
  await page.goto(`/w/${ws}/parts?kind=designed`);
  await expect(page.getByRole('link', { name: /Epoxy mix/ })).toHaveCount(0);
  // A material is just M and its number: no category to choose.
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await expect(dlg.getByRole('combobox', { name: 'Category', exact: true })).toHaveCount(0);
  await expect(dlg.getByText('Will be M_00002', { exact: true })).toBeVisible();
  await expect(dlg).toContainText('each lot of pieces is filed when it’s added');
  await shot(page, '25-new-material-number');
  await dlg.getByRole('button', { name: 'Cancel' }).click();
  // The format settings show the letters; the recipe letter is fixed now a recipe exists.
  await page.goto(`/w/${ws}/categories`);
  await expect(page.getByLabel('Material letter')).toHaveValue('M');
  await expect(page.getByLabel('Recipe letter')).toHaveValue('R');
  await expect(page.getByLabel('Recipe letter')).toBeDisabled();
  await page.getByLabel('Recipe letter').scrollIntoViewIfNeeded();
  await shot(page, '24-format-letters');
  expect(await noSideScroll(page)).toBe(true);
});
