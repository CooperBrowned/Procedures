import { expect, test, type Page } from '@playwright/test';

// MAKE-07/12/13: a run's stock is got before starting (picked and cut), completion follows what
// was made with a confirm for more than planned, and cancelling gives the stock back.

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

const shot = async (page: Page, name: string, fullPage = false) => {
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/${name}.jpg`, type: 'jpeg', quality: 70, fullPage });
};

/** A workspace with one 36 in 6061 bar, a fin bracket cut from a 4 in blank of it, and an open
 *  run of the procedure that makes one. Ends on the run page. */
async function openRun(page: Page) {
  await page.goto('/');
  const email = `runstock-${test.info().project.name}-${Date.now()}@example.test`;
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
  expect((await api(page, 'POST', inv('stock'), { part_id: rod.id, qty: '1', location_id: 'root', filed, size: { shape: 'round', l: '914.4', d: '25.4' }, total_paid: '20' })).status).toBe(201);
  let fin = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Fin bracket', category_id: 'm-st', form: 'count', tracking: 'serial' })).body.part;
  expect((await api(page, 'PUT', inv(`parts/${fin.id}/revisions/${fin.revisions[0].id}/bom`), { lines: [{ child_part_id: rod.id, qty: '1', blank: { shape: 'round', l: '101.6', d: '25.4' } }] })).status).toBe(200);
  fin = (await api(page, 'POST', inv(`parts/${fin.id}/revisions/${fin.revisions[0].id}/lock`))).body.part;

  const proc = (await api(page, 'POST', '/api/procedures', { title: 'Make a fin bracket', workspace_id: ws })).body.id as string;
  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByText('Parts', { exact: true }).click();
  await page.getByLabel('Add something it makes').fill('Fin');
  await page.getByRole('option', { name: /Fin bracket/ }).click();
  await expect(page.locator('.make-uses')).toContainText('1 blank');
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.keyboard.type('Cut and drill');
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  const lock = page.getByRole('dialog');
  await lock.getByLabel('I understand Rev A can never be edited again').check();
  await lock.getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(page.getByText('Locked', { exact: true }).first()).toBeVisible();
  await page.getByRole('button', { name: 'Start run' }).first().click();
  await page.getByRole('dialog').getByRole('button', { name: 'Start run' }).click();
  await expect(page).toHaveURL(/\/r\//);
  return { ws, inv, rod, runUrl: page.url() };
}

test('make_12 get stock at the start, confirm more than planned, cancel and un-cancel', async ({ page }) => {
  const { inv, rod } = await openRun(page);

  // MAKE-12: the run page says what to get, and Get stock cuts the blank now.
  const banner = page.getByTestId('run-stock');
  await expect(banner).toContainText('Get the stock before you start: 1 blank of 6061 round.');
  await shot(page, '41-run-get-stock');
  await banner.getByRole('button', { name: 'Get stock' }).click();
  const get = page.getByRole('dialog').filter({ hasText: 'Get stock for this run' });
  await expect(get.getByRole('combobox', { name: 'Stock item for 6061 round' })).toContainText('LT1');
  await expect(get.getByLabel('Blanks cut from this piece of 6061 round')).toHaveValue('1');
  await expect(get.getByRole('img', { name: 'Cut drawing' })).toBeVisible();
  await shot(page, '42-get-stock-dialog');
  await get.getByRole('button', { name: 'Take stock' }).click();
  await expect(get).toBeHidden();
  await expect(banner).toContainText('✓ Taken for this run: 6061 round 1 blank');
  await expect(banner.getByRole('button', { name: 'Get stock' })).toHaveCount(0);
  await expect(page.getByTestId('take-offcuts')).toContainText('one piece is left');
  await shot(page, '43-stock-taken');

  // MAKE-07: completing lists what was taken; making two of a one-off needs a confirm.
  const bar = page.getByRole('toolbar', { name: 'Step actions' });
  await bar.getByRole('button', { name: 'Complete', exact: true }).click();
  await bar.getByRole('button', { name: 'Complete run' }).click();
  const done = page.getByRole('dialog').filter({ hasText: 'Complete this run' });
  await expect(done.getByTestId('taken')).toContainText('Taken at the start');
  await done.getByLabel('Good').fill('2');
  const warn = done.getByTestId('cm-warnings');
  await expect(warn).toContainText('2 made (good and scrapped), but the run planned 1');
  await expect(done.getByRole('button', { name: 'Complete run' })).toBeDisabled();
  // Two made use two blanks: one taken at the start, the other picked here.
  await expect(done.getByText('Planning what was used')).toBeHidden();
  await expect(done.getByText('2 blanks needed')).toBeVisible();
  await expect(done.getByLabel('Blanks cut from this piece of 6061 round')).toHaveValue('1');
  await shot(page, '44-complete-over-plan');
  await done.getByRole('button', { name: 'Cancel' }).click();

  // MAKE-13: cancel the run; the blank goes back to stock as its own piece.
  await page.getByRole('button', { name: 'More actions' }).first().click();
  await page.getByRole('menuitem', { name: 'Cancel run' }).click();
  const cancel = page.getByRole('dialog').filter({ hasText: 'Cancel this run?' });
  const lines = cancel.getByTestId('cancel-line');
  await expect(lines).toHaveCount(1);
  await expect(lines.first()).toContainText('6061 round · 1 blank');
  await expect(lines.first().getByRole('button', { name: 'Back to stock' })).toHaveAttribute('aria-pressed', 'true');
  await shot(page, '45-cancel-run');
  await cancel.getByRole('button', { name: 'Cancel run' }).click();
  await expect(cancel).toBeHidden();
  await expect(page.locator('.page-status .tag', { hasText: 'Cancelled' })).toBeVisible();
  await expect(page.locator('.page-status .tag', { hasText: 'Open' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Complete run' })).toHaveCount(0);
  await expect(banner).toHaveCount(0);
  const pieces = (await api(page, 'GET', inv(`parts/${rod.id}/stock`))).body.items.filter((v: { item: { status: string } }) => v.item.status === 'ok');
  expect(pieces.length).toBe(2);
  await shot(page, '46-run-cancelled');

  // Un-cancel: open again, with its stock to get again.
  await page.getByRole('button', { name: 'More actions' }).first().click();
  await page.getByRole('menuitem', { name: 'Un-cancel run' }).click();
  const again = page.getByRole('dialog').filter({ hasText: 'Un-cancel this run?' });
  await expect(again).toContainText('get it again before starting');
  await again.getByRole('button', { name: 'Un-cancel' }).click();
  await expect(page.getByTestId('run-stock')).toContainText('Get the stock before you start');
});

test('make_12b cutting a bar from its own page for an open run takes it for that run', async ({ page }) => {
  const { ws, inv, rod, runUrl } = await openRun(page);
  const bar = (await api(page, 'GET', inv(`parts/${rod.id}/stock`))).body.items[0].item;
  await page.goto(`/w/${ws}/stock/${bar.id}`);
  await page.getByRole('button', { name: 'Cut', exact: true }).click();
  const cut = page.getByRole('dialog');
  await cut.getByRole('group', { name: 'The piece cut off' }).getByRole('button', { name: 'Use it in a run' }).click();
  await expect(cut.getByRole('button', { name: 'Cut for the run' })).toBeDisabled();
  await cut.getByTestId('for-run').selectOption({ label: 'Make a fin bracket Rev A Run 1' });
  await expect(cut.getByTestId('run-blank')).toContainText('Ø 1.000 × 4.000 in');
  await expect(cut.getByLabel('Blanks to cut')).toHaveValue('1');
  await expect(cut.getByLabel('What it’s for')).toHaveCount(0);
  await expect(cut.getByRole('img', { name: 'Cut drawing' })).toBeVisible();
  await expect(cut.getByRole('alert')).toHaveCount(0);
  await shot(page, '47-cut-for-a-run');
  await cut.getByRole('button', { name: 'Cut for the run' }).click();
  await expect(cut.getByTestId('cut-done')).toContainText('Make a fin bracket Rev A Run 1');
  await expect(cut.getByTestId('cut-done')).toContainText('31.875 in');
  await shot(page, '48-cut-for-a-run-done');
  await page.goto(runUrl);
  await expect(page.getByTestId('run-stock')).toContainText('✓ Taken for this run: 6061 round 1 blank');
});
