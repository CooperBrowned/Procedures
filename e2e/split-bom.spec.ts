import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// BOM-10: a serial part on a BOM is fitted or used up. BOM-11: an airbrake tube and its four flaps
// are split out of one section, each with its share, and a procedure making them uses one.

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

const noSideScroll = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1);

const shot = async (page: Page, name: string, fullPage = false) => {
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/${name}.jpg`, type: 'jpeg', quality: 70, fullPage });
};

test('bom_11 split a section into a tube and flaps, and choose fitted or used up', async ({ page }) => {
  await page.goto('/');
  const email = `split-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Airbrake shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'm', parent_id: null, code: 'M', name: 'Mechanical' },
      { id: 'm-ab', parent_id: 'm', code: 'AB', name: 'Airbrakes' },
    ],
  });
  const designed = async (name: string, tracking: string) =>
    (await api(page, 'POST', inv('parts'), { kind: 'designed', name, category_id: 'm-ab', form: 'count', tracking })).body.part;
  const section = await designed('Airbrake section', 'serial');
  await api(page, 'PATCH', inv(`parts/${section.id}`), { field: 'est_price', value: '100' });
  await api(page, 'POST', inv(`parts/${section.id}/revisions/${section.revisions[0].id}/lock`));
  await api(page, 'POST', inv('stock'), { part_id: section.id, qty: '1', location_id: 'root' });
  const tube = await designed('Airbrake tube', 'serial');
  const flap = await designed('Airbrake flap', 'lot');

  const addSection = async () => {
    await page.getByRole('button', { name: 'Edit', exact: true }).click();
    await page.getByRole('combobox', { name: 'Add a part to the BOM' }).fill('section');
    await page.getByRole('option', { name: /Airbrake section/ }).click();
  };

  // BOM-10: a serial part on the tube's BOM is fitted until it's set to used up.
  await page.goto(`/w/${ws}/parts/${tube.id}`);
  await addSection();
  const fit = page.getByLabel('How Airbrake section goes into this part');
  await expect(fit).toHaveValue('fitted');
  await fit.selectOption('used');
  await expect(fit).toHaveValue('used');
  await shot(page, '60-bom-used-up');
  // BOM-11: then split: the tube is the one piece of the section with 60% of it.
  await page.getByRole('button', { name: 'More for Airbrake section' }).click();
  await page.getByLabel('This part is cut out of Airbrake section along with other parts, like flaps cut out of a tube').check();
  await expect(page.getByLabel('Share of Airbrake section\'s cost and mass')).toHaveValue('100');
  await page.getByLabel('Share of Airbrake section\'s cost and mass').fill('60');
  await shot(page, '61-bom-split-form');
  await page.getByRole('button', { name: 'Split it' }).click();
  await expect(page.getByTestId('bom-split')).toHaveText('Split out of it: one from each, 60% of its cost and mass');
  await expect(fit).toHaveCount(0);
  await expect(page.locator('.bom-table tbody tr').first()).toContainText('$60.00');
  await page.getByRole('button', { name: 'Done editing' }).click();
  await api(page, 'POST', inv(`parts/${tube.id}/revisions/${tube.revisions[0].id}/lock`));

  // The flaps' line starts with what the tube leaves: 40%, between four.
  await page.goto(`/w/${ws}/parts/${flap.id}`);
  await addSection();
  await page.getByRole('button', { name: 'More for Airbrake section' }).click();
  await page.getByLabel('This part is cut out of Airbrake section along with other parts, like flaps cut out of a tube').check();
  const share = page.getByLabel('Share of Airbrake section\'s cost and mass');
  await expect(share).toHaveValue('40');
  await page.getByLabel('How many of this part one Airbrake section gives').fill('4');
  await expect(page.getByTestId('split-others')).toContainText('Also split out of it: Airbrake tube 60%. With this part, 100%.');
  await shot(page, '62-bom-split-flaps');
  await axe(page);
  await page.getByRole('button', { name: 'Split it' }).click();
  await expect(page.getByTestId('bom-split')).toHaveText('Split out of it: 4 from each, 40% of its cost and mass');
  await expect(page.locator('.bom-table tbody tr').first()).toContainText('1 gives 4');
  await expect(page.locator('.bom-table tbody tr').first()).toContainText('$10.00');
  await page.getByRole('button', { name: 'Done editing' }).click();
  await shot(page, '63-bom-split-line', true);
  expect(await noSideScroll(page)).toBe(true);
  await page.getByText('Can we build it?').click();
  await expect(page.getByTestId('max-buildable')).toContainText('4 can be built');
  await expect(page.getByTestId('check-split')).toHaveText('each gives 4');
  await api(page, 'POST', inv(`parts/${flap.id}/revisions/${flap.revisions[0].id}/lock`));

  // The section lists both, and its one piece is enough for 4 flaps.
  await page.goto(`/w/${ws}/parts/${section.id}`);
  const used = page.locator('.used-in li', { hasText: 'Airbrake flap' });
  await expect(used.getByTestId('used-split')).toContainText('split out of it: 4 from each, 40% of its cost');
  await expect(used.getByTestId('enough-for')).toHaveText('Enough for 4');
  await expect(page.getByTestId('split-total')).toHaveCount(0);
  await shot(page, '64-section-used-in', true);

  // A procedure making only flaps uses one section, split, and says it also gives a tube.
  const proc = (await api(page, 'POST', '/api/procedures', { title: 'Cut the airbrake section', workspace_id: ws })).body.id as string;
  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByText('Parts', { exact: true }).click();
  await page.getByLabel('Add something it makes').fill('flap');
  await page.getByRole('option', { name: /Airbrake flap/ }).click();
  const uses = page.locator('.make-uses');
  await expect(uses.locator('tr', { hasText: 'Airbrake section' })).toContainText('split into what it makes');
  await expect(page.locator('.make-panel')).toContainText('Splitting Airbrake section also gives 1 Airbrake tube');
  await page.getByLabel('Add something it makes').fill('tube');
  await page.getByRole('option', { name: /Airbrake tube/ }).click();
  await expect(page.locator('.make-panel')).not.toContainText('also gives');
  await expect(uses.locator('tbody tr')).toHaveCount(1);
  await shot(page, '65-procedure-split-uses');
  await axe(page);
});

test('bom_10 a procedure can fit what its BOM uses up', async ({ page }) => {
  await page.goto('/');
  const email = `fit-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Fit shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), { level_widths: [1, 2], categories: [{ id: 'm', parent_id: null, code: 'M', name: 'Mechanical' }, { id: 'm-ab', parent_id: 'm', code: 'AB', name: 'Airbrakes' }] });
  const designed = async (name: string) => (await api(page, 'POST', inv('parts'), { kind: 'designed', name, category_id: 'm-ab', form: 'count', tracking: 'serial' })).body.part;
  const section = await designed('Airbrake section');
  await api(page, 'POST', inv(`parts/${section.id}/revisions/${section.revisions[0].id}/lock`));
  const tube = await designed('Airbrake tube');
  await api(page, 'PUT', inv(`parts/${tube.id}/revisions/${tube.revisions[0].id}/bom`), { lines: [{ child_part_id: section.id, qty: '1', used_up: true }] });
  await api(page, 'POST', inv(`parts/${tube.id}/revisions/${tube.revisions[0].id}/lock`));
  const proc = (await api(page, 'POST', '/api/procedures', { title: 'Make a tube', workspace_id: ws })).body.id as string;

  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByText('Parts', { exact: true }).click();
  await page.getByLabel('Add something it makes').fill('tube');
  await page.getByRole('option', { name: /Airbrake tube/ }).click();
  const how = page.getByLabel('How Airbrake section goes in');
  await expect(how).toHaveValue('used');
  await expect(how.locator('option:checked')).toHaveText('Used up (as its BOM says)');
  await how.selectOption('fitted');
  await expect(how).toHaveValue('fitted');
  await expect(page.getByText('All changes saved')).toBeVisible();
  await shot(page, '66-procedure-fit-choice');
  // Back to the BOM's way drops the choice.
  await how.selectOption('used');
  await expect(how).toHaveValue('used');
});
