import { expect, test } from '@playwright/test';

// UI-08: the procedure and run lists have a sort menu. A procedure list's order lives in the URL;
// the Runs page remembers its order on the device.

test('sort_01 procedures sort by name in the URL; the Runs page remembers its order', async ({ page }) => {
  await page.goto('/');
  const email = `sort-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = await page.evaluate(async () => (await (await fetch('/api/workspaces', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ name: 'Sort team' }) })).json()).id as string);
  for (const title of ['Alpha', 'test 9', 'Test 10']) {
    await page.evaluate(
      async ({ ws, title }) => fetch('/api/procedures', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title, workspace_id: ws }) }),
      { ws, title },
    );
    await page.waitForTimeout(5);
  }

  await page.goto(`/w/${ws}/procedures`);
  const names = page.locator('.items .item-name');
  const sort = page.getByRole('combobox', { name: 'Sort procedures' });
  // Default: what I edited last.
  await expect(sort).toHaveValue('mine');
  await expect(names).toHaveText(['Test 10', 'test 9', 'Alpha']);
  await sort.selectOption({ label: 'Name A–Z' });
  await expect(page).toHaveURL(/[?&]sort=name\b/);
  await expect(names).toHaveText(['Alpha', 'test 9', 'Test 10']);
  await page.reload();
  await expect(sort).toHaveValue('name');
  await expect(names).toHaveText(['Alpha', 'test 9', 'Test 10']);
  // Back to the default clears it from the URL.
  await sort.selectOption({ label: 'Recently edited by me' });
  await expect(page).not.toHaveURL(/sort=/);
  await expect(names).toHaveText(['Test 10', 'test 9', 'Alpha']);

  await page.goto(`/w/${ws}/runs`);
  const runSort = page.getByRole('combobox', { name: 'Sort runs' });
  await expect(runSort).toHaveValue('mine');
  await runSort.selectOption({ label: 'Deadline soonest first' });
  await page.reload();
  await expect(runSort).toHaveValue('deadline');
  // Nothing overflows on a phone.
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect(overflow).toBeLessThanOrEqual(0);
});
