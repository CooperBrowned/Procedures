import { expect, test } from '@playwright/test';

// Workspace chores the way people reach for them (docs/ui-flows/workspace/): paste a list of
// addresses to add a whole team, with the role remembered; Install the app from the account menu.

test('ws_10 add several members at once; install the app', async ({ page }) => {
  await page.goto('/');
  const email = `ws10-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Lead' }) })).status, email)).toBe(200);
  const ws = await page.evaluate(async () => (await (await fetch('/api/workspaces', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: 'Rocket team' }) })).json()).id as string);

  await page.goto(`/w/${ws}/members`);
  const stamp = `${test.info().project.name}-${Date.now()}`;
  await page.getByLabel('Role for the person you add').selectOption('viewer');
  await page.getByLabel('Email addresses').fill(`a-${stamp}@example.test, b-${stamp}@example.test\n<c-${stamp}@example.test>`);
  await page.getByLabel('Email addresses').press('Enter');
  await expect(page.getByText('Added 3 people.')).toBeVisible();
  await expect(page.getByRole('heading', { name: '4 members' })).toBeVisible();
  await expect(page.getByLabel('Email addresses')).toHaveValue('');

  // The role is remembered for next time.
  await page.reload();
  await expect(page.getByLabel('Role for the person you add')).toHaveValue('viewer');

  // Rename in place: type and press Enter.
  await page.goto(`/w/${ws}/settings`);
  await page.getByLabel('Workspace name').fill('Rocket team (2027)');
  await page.getByLabel('Workspace name').press('Enter');
  await expect(page.getByText('Renamed')).toBeVisible();
  await expect(page.getByRole('button', { name: /^Workspace: Rocket team \(2027\)/ })).toBeVisible();

  // Install the app: the browser's prompt where it has one, else the steps.
  await page.getByRole('button', { name: /^Account:/ }).click();
  await page.getByRole('menuitem', { name: 'Install the app' }).click();
  await expect(page.getByRole('dialog', { name: 'Install the app' })).toBeVisible();
  await page.getByRole('dialog').getByRole('button', { name: 'OK' }).click();
});
