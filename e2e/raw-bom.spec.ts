import { expect, test, type Page } from '@playwright/test';

// §30 RAW-09/10: a raw material on a BOM is a blank size and a count; the build check counts
// blanks; a run cuts them on completion, with the cut drawing, and the piece left gets a label.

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

// AUDIT=1: screenshot each state for the UI review (ui-audit-shots/raw, gitignored).
const shot = async (page: Page, name: string, fullPage = false) => {
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/${name}.jpg`, type: 'jpeg', quality: 70, fullPage });
};

test('raw_09 a BOM blank, the build check in blanks, and a run that cuts them', async ({ page }) => {
  await page.goto('/');
  const email = `rawbom-${test.info().project.name}-${Date.now()}@example.test`;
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
  const rod = (await api(page, 'POST', inv('parts'), { kind: 'raw', name: '6061 round', category_id: 'm-st', form: 'count', tracking: 'lot', shape: 'round', factors: { density: '2.7' } })).body.part;
  expect((await api(page, 'POST', inv('stock'), { part_id: rod.id, qty: '2', location_id: 'root', filed, size: { shape: 'round', l: '914.4', d: '25.4' }, total_paid: '40' })).status).toBe(201);
  const fin = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Fin bracket', category_id: 'm-st', form: 'count', tracking: 'serial' })).body.part;

  // RAW-09: adding the rod to the BOM asks for the blank cut from it.
  await page.goto(`/w/${ws}/parts/${fin.id}`);
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.getByRole('combobox', { name: 'Add a part to the BOM' }).fill('6061');
  await page.getByRole('option', { name: /6061 round/ }).click();
  const form = page.getByRole('form', { name: 'Blank cut from 6061 round' });
  await expect(form).toContainText('Any piece at least this big fits.');
  await form.getByLabel('Length').fill('4');
  await form.getByLabel('Diameter').fill('1');
  await form.getByLabel('Blanks').fill('2');
  await shot(page, '10-bom-blank-form');
  await form.getByRole('button', { name: 'Add to BOM' }).click();
  await expect(page.getByTestId('bom-blank')).toHaveText('Blank Ø 1.000 × 4.000 in (Ø 25.40 × 101.60 mm)');
  // The blank's size can be changed on the line itself.
  await page.getByRole('button', { name: 'Edit blank for 6061 round' }).click();
  const edit = page.getByRole('form', { name: 'Blank cut from 6061 round' });
  await expect(edit.getByLabel('Length')).toHaveValue('4');
  await edit.getByLabel('Length').fill('5');
  await shot(page, '10b-bom-blank-edit');
  await edit.getByRole('button', { name: 'Save blank' }).click();
  await expect(page.getByTestId('bom-blank')).toHaveText('Blank Ø 1.000 × 5.000 in (Ø 25.40 × 127.00 mm)');
  await page.getByRole('button', { name: 'Edit blank for 6061 round' }).click();
  await edit.getByLabel('Length').fill('4');
  await edit.getByRole('button', { name: 'Save blank' }).click();
  await expect(page.getByTestId('bom-blank')).toHaveText('Blank Ø 1.000 × 4.000 in (Ø 25.40 × 101.60 mm)');
  await page.getByRole('button', { name: 'Done editing' }).click();
  await expect(page.locator('.bom-table tbody tr').first()).toContainText('2 blanks');
  await shot(page, '11-bom-blank-line', true);
  expect(await noSideScroll(page)).toBe(true);
  // Each 36 in bar gives 8 blanks of 4 in with a 1/8 in kerf: 16, so 8 brackets.
  await page.getByText('Can we build it?').click();
  await expect(page.getByTestId('max-buildable')).toContainText('8 can be built');
  await expect(page.getByTestId('check-blank')).toContainText('Ø 1.000 × 4.000 in');
  await shot(page, '12-build-check-blanks', true);
  await api(page, 'POST', inv(`parts/${fin.id}/revisions/${fin.revisions[0].id}/lock`));
  // The rod's page says what that is enough for.
  await page.goto(`/w/${ws}/parts/${rod.id}`);
  await expect(page.getByTestId('used-blanks')).toContainText('uses 2 blanks: Ø 1.000 × 4.000 in');
  await expect(page.getByTestId('enough-for')).toHaveText('Enough for 8');
  await shot(page, '13-raw-used-in', true);

  // A procedure that makes one; the uses table shows the blank.
  const proc = (await api(page, 'POST', '/api/procedures', { title: 'Make a fin bracket', workspace_id: ws })).body.id as string;
  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByText('Parts', { exact: true }).click();
  await page.getByLabel('Add something it makes').fill('Fin');
  await page.getByRole('option', { name: /Fin bracket/ }).click();
  const uses = page.locator('.make-uses');
  await expect(uses.getByTestId('uses-blank')).toContainText('Ø 1.000 × 4.000 in');
  await expect(uses).toContainText('2 blanks');
  await expect(uses).toContainText('16 blanks');
  await shot(page, '14-procedure-uses-blank', true);
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.keyboard.type('Cut and drill');
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  const confirm = page.getByRole('dialog');
  await confirm.getByLabel('I understand Rev A can never be edited again').check();
  await confirm.getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(page.getByText('Locked', { exact: true }).first()).toBeVisible();

  // RAW-10: run it; the completion screen picks the bar in blanks, with the cut drawn.
  await page.getByRole('button', { name: 'Start run' }).first().click();
  await page.getByRole('dialog').getByRole('button', { name: 'Start run' }).click();
  await expect(page).toHaveURL(/\/r\//);
  const bar = page.getByRole('toolbar', { name: 'Step actions' });
  await bar.getByRole('button', { name: 'Complete', exact: true }).click();
  await bar.getByRole('button', { name: 'Complete run' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByTestId('cm-blank')).toContainText('Blank Ø 1.000 × 4.000 in');
  await expect(dialog.getByRole('combobox', { name: 'Stock item for 6061 round' })).toContainText('LT1 · Ø1 × 36 in × 2 · 16 blanks · 1 cut');
  await expect(dialog.getByLabel('Blanks cut from this piece of 6061 round')).toHaveValue('2');
  const drawing = dialog.getByRole('img', { name: 'Cut drawing' });
  await expect(drawing.locator('[data-kind="used"]')).toHaveCount(1);
  await expect(drawing.locator('[data-dim="used"]')).toHaveText('4.000 in');
  await shot(page, '15-complete-cut-dialog');
  // Nothing in the dialog is wider than it (the drawing scales down on a phone).
  expect(await dialog.evaluate((d) => [...d.querySelectorAll('*')].every((el) => el.getBoundingClientRect().right <= d.getBoundingClientRect().right + 1))).toBe(true);
  await dialog.getByRole('button', { name: 'Complete run' }).click();
  await expect(page.getByRole('status').filter({ hasText: /Completed by .* read-only/ })).toBeVisible();

  // One bar was split: its offcut LT1-1 (36 − 2 × 4.125 = 27.75 in) is offered a label.
  const left = page.getByTestId('run-offcuts');
  // The run page's bar (with Back) fits a 360 px phone, and the toasts leave the banner in view.
  expect(await noSideScroll(page)).toBe(true);
  expect(await page.locator('.toast').count()).toBeLessThanOrEqual(2);
  expect(await page.locator('.page-status .tag').first().evaluate((t) => t.scrollWidth <= t.clientWidth + 1 && t.getBoundingClientRect().right <= (t.closest('.page-status') as HTMLElement).getBoundingClientRect().right + 1)).toBe(true);
  await expect(left).toContainText('one piece is left');
  await expect(left.getByRole('link', { name: /LT1-1 \(Ø1 × 27\.75 in\)/ })).toBeVisible();
  await shot(page, '16-offcut-banner');
  await left.getByRole('button', { name: 'Print label' }).click();
  const labels = page.getByRole('dialog').filter({ hasText: 'Label size' });
  await expect(labels).toContainText('Labels for the pieces left after cutting');
  const [download] = await Promise.all([page.waitForEvent('download'), labels.getByRole('button', { name: 'Text (.txt)' }).click()]);
  const text = await (await import('node:fs/promises')).readFile((await download.path())!, 'utf8');
  expect(text).toMatch(/LT1-1\t6061 round\t\d\dMST · Ø1.000×27.750 in/);
  const stock = (await api(page, 'GET', inv(`parts/${rod.id}/stock`))).body.items.map((v: { item: { qty: string; piece?: number } }) => [v.item.piece ?? 0, v.item.qty]);
  expect(stock.sort()).toEqual([
    [0, '1'],
    [1, '1'],
  ]);
});

test('raw_10 pieces already the blank size count as preferred', async ({ page }) => {
  await page.goto('/');
  const email = `rawpref-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Machine shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), { level_widths: [1, 2], categories: [{ id: 'm', parent_id: null, code: 'M', name: 'Mechanical' }, { id: 'm-st', parent_id: 'm', code: 'ST', name: 'Structures' }] });
  const filed = { year: (await api(page, 'GET', inv('tree'))).body.tree.year as number, category_id: 'm-st', reserved: false };
  const bar = (await api(page, 'POST', inv('parts'), { kind: 'raw', name: '6061 bar', category_id: 'm-st', form: 'count', tracking: 'lot', shape: 'block' })).body.part;
  const block = (l: string, w: string, h: string) => ({ shape: 'block', l, w, h });
  // Four 1 × 2 × 4 in blocks and one 1 × 2 × 13 in bar: 4 preferred, 3 more from the bar.
  expect((await api(page, 'POST', inv('stock'), { part_id: bar.id, qty: '4', location_id: 'root', filed, size: block('25.4', '50.8', '101.6') })).status).toBe(201);
  expect((await api(page, 'POST', inv('stock'), { part_id: bar.id, qty: '1', location_id: 'root', filed, size: block('25.4', '50.8', '330.2') })).status).toBe(201);
  const mount = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Motor mount', category_id: 'm-st', form: 'count', tracking: 'serial' })).body.part;
  const put = await api(page, 'PUT', inv(`parts/${mount.id}/revisions/${mount.revisions[0].id}/bom`), { lines: [{ child_part_id: bar.id, qty: '1', blank: block('25.4', '50.8', '101.6') }] });
  expect(put.status, JSON.stringify(put.body)).toBe(200);
  await page.goto(`/w/${ws}/parts/${mount.id}`);
  await page.getByText('Can we build it?').click();
  await expect(page.getByTestId('max-buildable')).toContainText('7 can be built');
  await expect(page.getByTestId('check-preferred')).toHaveText('(4 preferred)');
  await shot(page, '17-build-check-preferred', true);
  expect(await noSideScroll(page)).toBe(true);
});
