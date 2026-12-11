import { expect, test } from '@playwright/test';

// Creating and changing procedures the way people reach for it (docs/ui-flows/procedures/):
// the New procedure dialog says where it goes and remembers the folder; a locked procedure has a
// plain Edit button that starts the next revision; Home lists drafts in progress.

test('proc_01 where a new procedure goes, Edit on a locked one, drafts on Home', async ({ page }) => {
  await page.goto('/');
  const email = `proc-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Pat' }) })).status, email)).toBe(200);
  const ws = await page.evaluate(async () => (await (await fetch('/api/workspaces', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: 'Rocket team' }) })).json()).id as string);
  await page.evaluate(async (ws) => fetch('/api/folders', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: 'Avionics', parent_id: null, workspace_id: ws }) }), ws);

  // From the Procedures tab: it starts where you're looking (the top level); Change picks a folder.
  await page.goto(`/w/${ws}/procedures`);
  await page.getByRole('button', { name: 'New procedure' }).first().click();
  const dlg = page.getByRole('dialog');
  await expect(dlg.getByText('In: Rocket team')).toBeVisible();
  await dlg.getByRole('button', { name: 'Change' }).click();
  await dlg.getByRole('button', { name: /Avionics/ }).click();
  await expect(dlg.getByText('In: Rocket team › Avionics')).toBeVisible();
  await dlg.getByLabel('Title').fill('Arm the igniter');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page).toHaveURL(/\/p\/[^/]+\/rev\/A$/);
  const proc = /\/p\/([^/]+)\//.exec(page.url())![1]!;
  await expect(page.getByRole('link', { name: 'Avionics' }).first()).toBeVisible();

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
