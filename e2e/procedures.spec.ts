import { expect, test } from '@playwright/test';

// Creating and changing procedures the way people reach for it (docs/ui-flows/procedures/):
// the New procedure dialog files it under the category being browsed (PROC-03) and remembers it;
// the list browses and searches by category; a locked procedure has a plain Edit button that
// starts the next revision; Home lists drafts in progress.

test('proc_01 where a new procedure goes, Edit on a locked one, drafts on Home', async ({ page }) => {
  await page.goto('/');
  const email = `proc-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Pat' }) })).status, email)).toBe(200);
  const ws = await page.evaluate(async () => (await (await fetch('/api/workspaces', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: 'Rocket team' }) })).json()).id as string);
  const tree = { level_widths: [1, 2], categories: [{ id: 'l', parent_id: null, code: 'L', name: 'Launch vehicle' }, { id: 'l-av', parent_id: 'l', code: 'AV', name: 'Avionics' }] };
  await page.evaluate(async ([ws, tree]) => fetch(`/api/workspaces/${ws}/inv/tree`, { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(tree) }), [ws, tree] as const);

  // From the Procedures tab, browsed into Launch vehicle › Avionics: it's filed there.
  await page.goto(`/w/${ws}/procedures`);
  await page.getByRole('list', { name: 'Categories' }).getByRole('link', { name: /Launch vehicle/ }).click();
  await page.getByRole('list', { name: 'Categories' }).getByRole('link', { name: /Avionics/ }).click();
  await expect(page.getByRole('navigation', { name: 'Category' })).toContainText('Avionics');
  await page.getByRole('button', { name: 'New procedure' }).first().click();
  const dlg = page.getByRole('dialog');
  await expect(dlg.getByLabel('Category')).toHaveValue('l-av');
  await dlg.getByLabel('Title').fill('Arm the igniter');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page).toHaveURL(/\/p\/[^/]+\/rev\/A$/);
  const proc = /\/p\/([^/]+)\//.exec(page.url())![1]!;
  await expect(page.getByRole('link', { name: 'Avionics' }).first()).toBeVisible();
  // PROC-04: numbered like a part, with its revision.
  await expect(page.getByTestId('procedure-number')).toHaveText(/^P\d{5}A$/);

  // The list counts it under its category, finds it by search, and Category… unfiles it.
  await page.goto(`/w/${ws}/procedures`);
  await expect(page.getByRole('list', { name: 'Categories' }).getByRole('link', { name: /Launch vehicle/ })).toContainText('1 procedure');
  await page.getByLabel('Search procedures').fill('igniter');
  await expect(page.getByRole('list', { name: 'Procedures' }).getByRole('link')).toHaveCount(1);
  const number = (await page.getByTestId('procedure-number').first().textContent())!;
  await page.getByLabel('Search procedures').fill(number);
  await expect(page.getByRole('list', { name: 'Procedures' }).getByRole('link')).toHaveCount(1);
  await page.goto(`/p/${proc}`);
  await page.getByRole('button', { name: 'More actions' }).first().click();
  await page.getByRole('menuitem', { name: 'Category…' }).click();
  await page.getByRole('dialog').getByLabel('Category').selectOption('');
  await page.getByRole('dialog').getByRole('button', { name: 'Save' }).click();
  await expect(page.getByRole('navigation', { name: 'Location' })).not.toContainText('Avionics');
  await page.goto(`/w/${ws}/procedures`);
  await expect(page.getByRole('link', { name: /Not filed/ })).toContainText('1 procedure');

  // Write a step and lock Rev A.
  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.getByLabel('Step 1 title').fill('Check continuity');
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  await page.getByRole('dialog').getByLabel('I understand Rev A can never be edited again').check();
  await page.getByRole('dialog').getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(page.getByText('Locked', { exact: true }).first()).toBeVisible();

  // The procedure page: Edit explains and starts Rev B.
  await page.goto(`/p/${proc}`);
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await expect(page.getByRole('dialog').getByText('Runs keep using Rev A until Rev B is locked.')).toBeVisible();
  await page.getByRole('dialog').getByRole('button', { name: 'Start Rev B' }).click();
  await expect(page).toHaveURL(/\/rev\/B$/);

  // Home lists the draft.
  await page.goto(`/w/${ws}`);
  await expect(page.getByRole('heading', { name: 'Drafts in progress' })).toBeVisible();
  await page.getByRole('link', { name: /Arm the igniter.*Rev B/ }).click();
  await expect(page).toHaveURL(/\/rev\/B$/);
});
