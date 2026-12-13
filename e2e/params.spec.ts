import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// M14 (moved from M13): parameter templates on a category prompt new parts for values, the
// parts list filters on them, and part photos upload and show (PART-04, PART-06).

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

async function axe(page: Page) {
  const r = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  expect(r.violations.map((v) => `${v.id} ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([]);
}

test('part_06 parameter templates, filters and photos', async ({ browser }) => {
  const page = await (await browser.newContext()).newPage();
  await page.goto('/');
  const email = `pt-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Pat' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Electronics bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  expect((await api(page, 'PUT', inv('tree'), { level_widths: [1, 2], categories: [{ id: 'e', parent_id: null, code: 'E', name: 'Electronics' }, { id: 'e-r', parent_id: 'e', code: 'RS', name: 'Resistors' }] })).status).toBe(200);

  // An admin adds templates in the categories editor.
  await page.goto(`/w/${ws}/categories`);
  await page.getByRole('button', { name: 'Show sub-categories of Electronics' }).click();
  await page.getByRole('button', { name: 'Actions for Resistors' }).click();
  await page.getByRole('menuitem', { name: 'Parameters…' }).click();
  await page.getByRole('button', { name: 'Add parameter' }).click();
  await page.getByLabel('Parameter 1 name').fill('Resistance');
  await page.getByLabel('Parameter 1 unit').fill('Ω');
  await page.getByRole('button', { name: 'Add parameter' }).click();
  await page.getByLabel('Parameter 2 name').fill('Package');
  await axe(page);
  await page.getByRole('button', { name: 'Save parameters' }).click();
  await expect(page.locator('.cat-tree.card')).toContainText('asks for Resistance (Ω), Package');

  // New parts in Resistors are asked for them.
  for (const [value, pkg] of [
    ['4700', '0603'],
    ['100', '0402'],
  ]) {
    await page.goto(`/w/${ws}/parts?category=e-r`);
    await page.getByRole('button', { name: 'New part' }).first().click();
    const dlg = page.getByRole('dialog', { name: 'New part' });
    await dlg.getByRole('button', { name: 'Catalogue' }).click();
    await dlg.getByLabel('Name').fill(`${value} Ω ${pkg}`);
    await dlg.getByLabel('Resistance (Ω)').fill(value);
    await dlg.getByLabel('Package').fill(pkg);
    await dlg.getByRole('button', { name: 'Create' }).click();
    await expect(page.getByRole('heading', { name: `${value} Ω ${pkg}` })).toBeVisible();
  }
  await expect(page.getByText('Package')).toBeVisible();

  // A photo, made on the page as a real JPEG so it goes through compression (IMG-01).
  const jpeg = await page.evaluate(async () => {
    const c = document.createElement('canvas');
    c.width = 64;
    c.height = 48;
    const g = c.getContext('2d')!;
    g.fillStyle = '#c33';
    g.fillRect(0, 0, 64, 48);
    const blob: Blob = await new Promise((r) => c.toBlob((b) => r(b!), 'image/jpeg', 0.9));
    return Array.from(new Uint8Array(await blob.arrayBuffer()));
  });
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.getByLabel('Add photos of 100 Ω 0402').setInputFiles({ name: 'r.jpg', mimeType: 'image/jpeg', buffer: Buffer.from(jpeg) });
  const thumb = page.getByRole('button', { name: 'View photo 1 of 100 Ω 0402' });
  await expect(thumb).toBeVisible();
  // Lazy-loaded: WebKit fetches it only once it is near the screen.
  await thumb.scrollIntoViewIfNeeded();
  await expect.poll(() => thumb.locator('img').evaluate((i: HTMLImageElement) => i.naturalWidth)).toBe(64);
  await axe(page);

  // The list filters on a range.
  await page.goto(`/w/${ws}/parts?category=e-r`);
  await page.getByText('Filter by parameter').click();
  await page.getByLabel('Resistance (Ω)').fill('1000..10000');
  await expect(page.getByRole('link', { name: /4700 Ω 0603/ })).toBeVisible();
  await expect(page.getByRole('link', { name: /100 Ω 0402/ })).toHaveCount(0);
  expect(new URL(page.url()).searchParams.get('p:Resistance')).toBe('1000..10000');
});

test('part_06 required parameters: ticked in the editor, asked for by new parts, missing on older ones', async ({ page }) => {
  await page.goto('/');
  const email = `ptr-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Pat' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Metal rack' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  const categories = [
    { id: 'm', parent_id: null, code: 'M', name: 'Material' },
    { id: 'm-al', parent_id: 'm', code: 'AL', name: 'Aluminium', params: [{ name: 'Alloy', unit: null }] },
  ];
  expect((await api(page, 'PUT', inv('tree'), { level_widths: [1, 2], categories })).status).toBe(200);
  const old = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'Old bar', category_id: 'm-al', form: 'count', tracking: 'none' })).body.part;

  await page.goto(`/w/${ws}/categories`);
  await page.getByRole('button', { name: 'Show sub-categories of Material' }).click();
  await page.getByRole('button', { name: 'Actions for Aluminium' }).click();
  await page.getByRole('menuitem', { name: /Parameters/ }).click();
  await page.getByLabel('Parameter 1 required').check();
  await axe(page);
  await page.getByRole('button', { name: 'Save parameters' }).click();
  await expect(page.locator('.cat-tree.card')).toContainText('asks for Alloy (required)');

  // The older part shows what it lacks, in the header and its Parameters.
  await page.goto(`/w/${ws}/parts/${old.id}`);
  await expect(page.getByRole('link', { name: 'Missing Alloy' })).toBeVisible();
  await expect(page.getByTestId('missing-param')).toHaveText('Missing: this category requires it');
  await axe(page);

  // A new part can't be made without it.
  await page.goto(`/w/${ws}/parts?category=m-al`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  const dlg = page.getByRole('dialog', { name: 'New part' });
  await dlg.getByRole('button', { name: 'Catalogue' }).click();
  await dlg.getByLabel('Name').fill('6061 bar');
  await expect(dlg.getByLabel(/Alloy/)).toHaveAttribute('required', '');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(dlg).toBeVisible();
  await dlg.getByLabel(/Alloy/).fill('6061-T6');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByRole('heading', { name: '6061 bar' })).toBeVisible();
  await expect(page.locator('dl.kv.card')).toContainText('6061-T6');
  await expect(page.getByRole('link', { name: /^Missing/ })).toHaveCount(0);
});
