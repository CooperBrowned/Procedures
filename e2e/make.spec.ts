import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// M16: declare what a procedure makes in the editor, run it, pick stock at a part check and
// complete it from the completion screen (MAKE-01/02/04/06/07/10).

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

const axe = (page: Page) =>
  new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'])
    .exclude('.toasts')
    .analyze()
    .then((r) => expect(r.violations.map((v) => `${v.id}: ${v.nodes.map((n) => `${n.html.slice(0, 60)} ${n.failureSummary}`).join(' / ')}`)).toEqual([]));

test('make_07 build a battery pack from stock in the browser', async ({ browser }) => {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/');
  const email = `make-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);

  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Build shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
    ],
  });
  const cells = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: '18650 cell', category_id: 'e-pw', form: 'count', tracking: 'lot' })).body.part;
  const pack = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Battery pack', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body.part;
  await api(page, 'PUT', inv(`parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), { lines: [{ child_part_id: cells.id, qty: '4' }] });
  await api(page, 'POST', inv(`parts/${pack.id}/revisions/${pack.revisions[0].id}/lock`));
  await api(page, 'POST', inv('stock'), { part_id: cells.id, qty: '10', location_id: 'root' });
  await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'Kapton tape', category_id: 'e-pw', form: 'count', tracking: 'none' });
  const proc = (await api(page, 'POST', '/api/procedures', { title: 'Build a battery pack', workspace_id: ws })).body.id as string;

  // MAKE-01/02: the Parts panel declares what it makes; the server lists what that uses.
  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByText('Parts', { exact: true }).click();
  await expect(page.getByText('If this procedure builds something')).toBeVisible();
  await page.getByLabel('Add something it makes').fill('Battery');
  await page.getByRole('option', { name: /Battery pack/ }).click();
  const uses = page.locator('.make-uses');
  await expect(uses).toContainText('18650 cell');
  await expect(uses).toContainText('4 ea');
  // Something not on the BOM is a + row under the same table; take it off again (it has no stock).
  await page.getByLabel(/Add something not on the BOM/).fill('Kapton');
  await page.getByRole('option', { name: /Kapton tape/ }).click();
  await expect(uses.locator('tr', { hasText: 'Kapton tape' })).toContainText('not on the BOM');
  await page.getByRole('button', { name: 'Remove Kapton tape' }).click();
  await expect(uses).not.toContainText('Kapton tape');

  // A step with a part check for the cells.
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.keyboard.type('Weld the cells');
  await page.getByLabel('Add a verification').first().selectOption({ label: 'Part used' });
  await page.keyboard.type('Cells');
  await page.getByLabel('Stock picked for').selectOption({ label: '18650 cell (ea)' });
  await expect(page.getByText('All changes saved')).toBeVisible();
  await axe(page);

  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  const confirm = page.getByRole('dialog');
  await confirm.getByLabel('I understand Rev A can never be edited again').check();
  await confirm.getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(page.getByText('Locked', { exact: true }).first()).toBeVisible();
  // The locked revision still says what a run makes and uses, open and read-only.
  const parts = page.locator('.make-panel');
  await expect(parts.locator('summary')).toContainText('Makes Battery pack · uses 1 part');
  await expect(parts.locator('.make-uses')).toContainText('18650 cell');
  await expect(parts.getByLabel('Add something it makes')).toHaveCount(0);
  await expect(parts.getByText('Installs')).toHaveCount(0);
  await expect(parts.locator('input')).toHaveCount(0);

  // Run it: pick the lot at the part check, complete the step.
  await page.getByRole('button', { name: 'Start run' }).first().click();
  // MAKE-06 in the dialog: 10 cells, 4 a run.
  await expect(page.getByRole('dialog').getByText('Stock for 2 runs.')).toBeVisible();
  await page.getByRole('dialog').getByRole('button', { name: 'Start run' }).click();
  await expect(page).toHaveURL(/\/r\//);
  // The pack's serial number is given at the start, so a step can have it written on the part.
  const makes = page.getByRole('status', { name: 'What this run makes' });
  await expect(makes).toContainText(/Battery pack\s+S\d+A\s+·\s+Serial\s+SN1/);
  // LBL-07: its label can be printed now, to go on the pack as it's built.
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/37-run-makes.jpg`, quality: 70 });
  await makes.getByRole('button', { name: 'Print label' }).click();
  const labels = page.getByRole('dialog', { name: 'Labels for what this run makes' });
  await expect(labels.getByText('The QR code opens the run until it’s completed, then the stock item it made')).toBeVisible();
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/38-run-label.jpg`, quality: 70 });
  await page.keyboard.press('Escape');
  await expect(labels).toHaveCount(0);
  await page.getByLabel('Stock used for Cells').selectOption({ index: 1 });
  await page.getByLabel('How much').fill('4');
  await page.getByRole('button', { name: 'Add', exact: true }).click();
  await expect(page.locator('.part-check')).toContainText('LT1 × 4');
  const bar = page.getByRole('toolbar', { name: 'Step actions' });
  await bar.getByRole('button', { name: 'Complete', exact: true }).click();

  // MAKE-07: the completion screen, pre-filled from the part check.
  await bar.getByRole('button', { name: 'Complete run' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByText('from the part check')).toBeVisible();
  await expect(dialog.getByText('serial from SN1')).toBeVisible();
  // The dialog fades in; check contrast once it's fully shown.
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running'));
  await axe(page);
  await dialog.getByRole('button', { name: 'Complete run' }).click();
  await expect(page.getByRole('status').filter({ hasText: /Completed by .* read-only/ })).toBeVisible();
  // Each made item is linked, with labels one tap away.
  await expect(page.getByRole('status').getByRole('link', { name: /SN1/ })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Print label' })).toBeVisible();

  // MAKE-10: the pack is in stock and the cells went down.
  expect((await api(page, 'GET', inv(`parts/${cells.id}/stock`))).body.available).toBe('6');
  const packs = (await api(page, 'GET', inv(`parts/${pack.id}/stock`))).body.items;
  expect(packs.map((v: { item: { serial: string } }) => v.item.serial)).toEqual(['SN1']);

  // RUN-01a: once Rev B of the pack is locked, starting another run of this one (which makes Rev A) warns.
  const packB = (await api(page, 'POST', inv(`parts/${pack.id}/revisions`), {})).body.part;
  await api(page, 'PUT', inv(`parts/${pack.id}/revisions/${packB.revisions.at(-1).id}/bom`), { lines: [{ child_part_id: cells.id, qty: '4' }] });
  expect((await api(page, 'POST', inv(`parts/${pack.id}/revisions/${packB.revisions.at(-1).id}/lock`))).status).toBe(200);
  await page.goto(`/p/${proc}`);
  await page.getByRole('button', { name: 'Start run' }).first().click();
  const stale = page.getByRole('dialog').getByTestId('stale-output');
  await expect(stale).toContainText('Battery pack Rev A has been superseded by Rev B');
  await expect(page.getByRole('dialog').getByRole('button', { name: 'Start run' })).toBeEnabled();
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/40-start-run-superseded.jpg`, quality: 70 });
  await page.keyboard.press('Escape');

  // The pack's page says what builds it (link-a-procedure-to-what-it-builds.md).
  await page.goto(`/w/${ws}/parts/${pack.id}`);
  await expect(page.getByRole('heading', { name: 'Made by' })).toBeVisible();
  await expect(page.getByRole('link', { name: 'Build a battery pack' })).toBeVisible();

  // The Runs view lists the finished run under Completed.
  await page.goto(`/w/${ws}/runs`);
  await page.getByRole('link', { name: 'Completed' }).click();
  await expect(page.getByRole('link', { name: /Build a battery pack Rev A Run 1/ })).toBeVisible();
  await axe(page);

  // A designed part nobody builds yet: New build procedure starts one that makes it.
  const harness = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Wire harness', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body.part;
  await page.goto(`/w/${ws}/parts/${harness.id}`);
  await expect(page.getByText('No procedure builds this yet.')).toBeVisible();
  await page.getByRole('button', { name: 'New build procedure' }).click();
  await expect(page.getByRole('dialog').getByLabel('Title')).toHaveValue('Build Wire harness');
  await page.getByRole('dialog').getByRole('button', { name: 'Create' }).click();
  await expect(page).toHaveURL(/\/p\/[^/]+\/rev\/A$/);
  await expect(page.locator('.make-panel summary')).toContainText('Makes Wire harness');
});
