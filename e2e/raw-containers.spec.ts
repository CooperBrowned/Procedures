import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// RAW-17/18, STK-08 (2026-12-16): filament is "how many spools" unless it's flight-critical,
// then each spool is a lot with an empty weight, counted by putting it on the scale whole.
// Stock with no price paid is worth its estimated price.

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
    .then((r) => expect(r.violations.map((v) => v.id)).toEqual([]));

// RAW-12: a material's stock is filed when it's added.
const fileUnder = async (dlg: ReturnType<Page['getByRole']>) => {
  const filed = dlg.getByRole('group', { name: 'Filed under' });
  await filed.getByLabel('Filed under', { exact: true }).selectOption('g');
  await filed.getByLabel('Filed under, level 2').selectOption('g-pr');
};

const shot = async (page: Page, name: string, el?: ReturnType<Page['getByRole']>) => {
  if (process.env.AUDIT) await (el ?? page).screenshot({ path: `ui-audit-shots/${name}-${test.info().project.name}.png` });
};

test('raw_17_18 filament in spools; a flight-critical spool counted on the scale', async ({ page }) => {
  await page.goto('/');
  const email = `spools-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Print shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'g', parent_id: null, code: 'G', name: 'Ground' },
      { id: 'g-pr', parent_id: 'g', code: 'PR', name: 'Printing' },
    ],
  });

  // Everyday filament: just how many spools.
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  const dlg = page.getByRole('dialog');
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await dlg.getByLabel('Name').fill('PETG black');
  await dlg.getByRole('button', { name: /Filament/ }).click();
  await expect(dlg.getByTestId('flight-critical')).not.toBeChecked();
  await expect(dlg.getByTestId('new-tare')).toHaveCount(0);
  await shot(page, 'filament-new', dlg);
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByRole('heading', { name: 'PETG black' })).toBeVisible();
  await expect(page.getByTestId('filament-tracking')).toContainText('Untracked');
  const petg = page.url().split('/').at(-1)!;
  await api(page, 'PATCH', inv(`parts/${petg}`), { field: 'est_price', value: '0.02' });
  await page.reload();

  await page.getByRole('button', { name: 'Add stock' }).click();
  const add = page.getByRole('dialog');
  await fileUnder(add);
  await add.getByLabel('Quantity').fill('2');
  await expect(add.getByLabel('Unit')).toHaveValue('spools');
  await add.getByRole('button', { name: 'Add stock' }).click();
  await expect(add.getByRole('status')).toContainText('Added 2 spools (2 kg) of PETG black');
  await add.getByRole('button', { name: 'Done' }).click();
  await expect(page.getByTestId('available')).toHaveText('2 spools (2 kg)');
  // No price paid: worth its estimated price, and it says so.
  await expect(page.locator('.stock-summary')).toContainText('worth about $40.00 (includes estimated prices)');
  await shot(page, 'filament-part');

  // Flight-critical: a lot per spool, each with its empty weight.
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await dlg.getByLabel('Name').fill('CF nylon');
  await dlg.getByRole('button', { name: /Filament/ }).click();
  await dlg.getByTestId('flight-critical').check();
  await dlg.getByTestId('new-tare').fill('240');
  await axe(page);
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByRole('heading', { name: 'CF nylon' })).toBeVisible();
  await expect(page.getByTestId('filament-tracking')).toContainText('Flight-critical');

  await page.getByRole('button', { name: 'Add stock' }).click();
  await fileUnder(add);
  await add.getByTestId('containers').fill('3');
  // Each holds a full spool, in kg: never "1 spools".
  await expect(add.getByLabel('Each spool holds')).toHaveValue('1');
  await expect(add.getByLabel('Unit')).toHaveValue('kg');
  await expect(add.getByTestId('add-tare')).toHaveValue('240');
  await expect(add.getByText('These become lots LT1 to LT3, one per spool.')).toBeVisible();
  await axe(page);
  await shot(page, 'containers-add', add);
  await add.getByRole('button', { name: 'Add stock' }).click();
  await expect(add.getByRole('status')).toContainText('Added 3 spools, each 1 spool (1 kg), of CF nylon');
  await expect(add.getByRole('status')).toContainText('lots LT1 to LT3');
  await add.getByRole('button', { name: 'Done' }).click();

  // Weigh LT1 whole: 1.1 kg on the scale less the 240 g spool.
  await page.getByRole('link', { name: /LT1/ }).first().click();
  await expect(page.getByRole('heading', { name: /CF nylon LT1/ })).toBeVisible();
  await page.getByRole('button', { name: 'More actions' }).click();
  await page.getByRole('menuitem', { name: 'Count…' }).click();
  const count = page.getByRole('dialog');
  await expect(count.getByTestId('by-weight')).toHaveAttribute('aria-pressed', 'true');
  await count.getByTestId('gross').fill('1.1');
  await count.getByLabel('Unit').selectOption('kg');
  await expect(count.getByTestId('weigh-note')).toContainText('Less 240 g for the empty spool: 0.86 spools (860 g)');
  await count.getByRole('button', { name: 'Spot check' }).click();
  await axe(page);
  await shot(page, 'weigh-count', count);
  await count.getByRole('button', { name: 'Count', exact: true }).click();
  await expect(page.getByTestId('item-qty')).toHaveText('0.86 spools (860 g)');
  await expect(page.locator('.stock-history')).toContainText('1100 g on the scale, less 240 g for the empty container');
  await axe(page);
  await shot(page, 'weighed-item');
});
