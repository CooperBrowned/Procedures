import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// RAW-16: making a raw material that's probably one we have already: the dialog says so, lists
// it, and lets the person go back or create it anyway.

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

test('raw_16 a similar material is named before a duplicate is made', async ({ page }) => {
  await page.goto('/');
  const email = `similar-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Material shelf' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'm', parent_id: null, code: 'M', name: 'Material' },
      { id: 'm-al', parent_id: 'm', code: 'AL', name: 'Aluminium' },
    ],
  });
  const existing = (await api(page, 'POST', inv('parts'), { kind: 'raw', name: '6061 Rectangular Stock', category_id: '', form: 'count', tracking: 'lot', shape: 'block' })).body.part;

  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  const dlg = page.getByRole('dialog');
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await dlg.getByLabel('Name').fill('Aluminum');
  await dlg.getByRole('button', { name: /Block/ }).click();
  await dlg.getByRole('button', { name: 'Create' }).click();
  const warn = page.getByTestId('similar-materials');
  await expect(warn).toContainText('A similar material already exists');
  await expect(warn.getByRole('link')).toHaveText(/M\d{5} 6061 Rectangular Stock/);
  await expect(warn).toBeFocused();
  const r = await new AxeBuilder({ page }).include('dialog[open]').withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  expect(r.violations.map((v) => v.id)).toEqual([]);
  if (process.env.AUDIT) await dlg.screenshot({ path: `ui-audit-shots/similar-${test.info().project.name}.png` });

  // Go back: the form again, nothing made.
  await warn.getByRole('button', { name: 'Go back' }).click();
  await expect(warn).toHaveCount(0);
  await expect(dlg.getByRole('button', { name: 'Create' })).toBeVisible();
  // Another grade isn't the same material: it's made straight away.
  await dlg.getByLabel('Name').fill('7075 bar');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByTestId('shape')).toContainText('Block');
  await expect(page.getByRole('heading', { name: '7075 bar' })).toBeVisible();

  // Opening the one listed goes to it; Create anyway makes the new one.
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await dlg.getByLabel('Name').fill('Aluminium block');
  await dlg.getByRole('button', { name: /Block/ }).click();
  await dlg.getByRole('button', { name: 'Create' }).click();
  await warn.getByRole('link', { name: /6061 Rectangular Stock/ }).click();
  await expect(page).toHaveURL(new RegExp(`/parts/${existing.id}$`));
  await expect(dlg).toHaveCount(0);

  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await dlg.getByLabel('Name').fill('Aluminum');
  await dlg.getByRole('button', { name: /Block/ }).click();
  await dlg.getByRole('button', { name: 'Create' }).click();
  await warn.getByRole('button', { name: 'Create anyway' }).click();
  await expect(page.getByRole('heading', { name: 'Aluminum' })).toBeVisible();
});
