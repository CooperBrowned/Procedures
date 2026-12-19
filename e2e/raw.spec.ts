import { expect, test, type Page } from '@playwright/test';

// §30 Raw material: create a raw part with a shape, add pieces typed in inches (fractions too),
// cut one with the drawing, label the offcut, and find the pieces a size fits (RAW-01..08).

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

const noSideScroll = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1);

// AUDIT=1: screenshot each state for the UI review (ui-audit-shots/raw, gitignored).
const shot = async (page: Page, name: string, fullPage = false) => {
  if (process.env.AUDIT) await page.screenshot({ path: `ui-audit-shots/raw/${test.info().project.name}/${name}.jpg`, type: 'jpeg', quality: 70, fullPage });
};

test('raw_01 raw material: shape, sizes in inches, a cut with its drawing, the offcut labeled, fits', async ({ page }) => {
  await page.goto('/');
  const email = `raw-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Raw bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'm', parent_id: null, code: 'M', name: 'Material' },
      { id: 'm-al', parent_id: 'm', code: 'AL', name: 'Aluminum' },
    ],
  });

  // New part: Raw material, Round, with a density.
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  const dlg = page.getByRole('dialog');
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await dlg.getByLabel('Name').fill('6061-T6 round');
  // IPN-01: a material has no category: just its number.
  await expect(dlg.getByLabel('Category', { exact: true })).toHaveCount(0);
  await expect(dlg).toContainText('Will be M00001');
  await dlg.getByRole('button', { name: /Round/ }).click();
  await dlg.getByLabel('Density (g/cm³)').fill('2.7');
  // RAW-13: optionally, where its pieces go unless someone picks another.
  await dlg.getByLabel('Pieces filed under (optional)', { exact: true }).selectOption('m');
  await dlg.getByLabel('Pieces filed under (optional), level 2').selectOption('m-al');
  await expect(dlg).toContainText('Will be M00001');
  await shot(page, '01-new-raw-part');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByTestId('shape')).toContainText('Round');
  await expect(page.locator('.tag', { hasText: 'Raw material' })).toBeVisible();
  await expect(page.getByTestId('kerf')).toHaveText('0.125 in (3.18 mm) (default)');
  await expect(page.getByTestId('piece-category')).toContainText(/\d\dMAL Material › Aluminum/);
  // It can be cleared and set again from the part page; the history says so.
  const pc = page.getByTestId('piece-category');
  await pc.getByRole('button', { name: 'Change…' }).click();
  const pcDlg = page.getByRole('dialog', { name: 'Pieces filed under' });
  await expect(pcDlg.getByLabel('Filed under, level 2')).toHaveValue('m-al');
  await shot(page, '02a-piece-category-dialog');
  await pcDlg.getByRole('button', { name: 'No default' }).click();
  await expect(pc).toContainText('Not set');
  await pc.getByRole('button', { name: 'Change…' }).click();
  await pcDlg.getByLabel('Filed under', { exact: true }).selectOption('m');
  await pcDlg.getByLabel('Filed under, level 2').selectOption('m-al');
  await pcDlg.getByRole('button', { name: 'Save' }).click();
  await expect(pc).toContainText(/\d\dMAL Material › Aluminum/);
  await shot(page, '02-raw-part-page', true);

  // RAW-12: with no category of its own, a material is found under the Materials row.
  await page.goto(`/w/${ws}/parts`);
  const row = page.getByTestId('materials-row');
  await expect(row).toContainText('1 material');
  await expect(row.locator('svg.icon-block')).toBeVisible();
  await shot(page, '02b-materials-row');
  await row.click();
  await expect(page).toHaveURL(/kind=raw/);
  await expect(page.getByRole('navigation', { name: 'Category' })).toContainText('Materials');
  await expect(page.getByRole('list', { name: 'Categories' })).toHaveCount(0);
  await expect(page.getByRole('link', { name: /6061-T6 round/ }).first()).toBeVisible();
  await page.getByRole('navigation', { name: 'Category' }).getByRole('link', { name: 'All parts' }).click();
  await expect(page.getByTestId('materials-row')).toBeVisible();
  await page.getByRole('link', { name: /6061-T6 round/ }).first().click();
  await expect(page.getByTestId('shape')).toContainText('Round');

  // Add 3 pieces of 1 in × 36 in, typed as a fraction and in mm.
  await page.getByRole('button', { name: 'Add stock' }).click();
  const add = page.getByRole('dialog');
  const size = add.getByRole('group', { name: 'Size of each piece', exact: true });
  await size.getByLabel('Length').fill('36');
  await size.getByLabel('Diameter').fill('25.4 mm');
  await expect(size).toContainText('1.000 in');
  await add.getByLabel('Pieces').fill('3');
  // RAW-12/13: its pieces are filed when added, under its default to start with.
  const filedUnder = add.getByRole('group', { name: 'Filed under' });
  await expect(filedUnder.getByLabel('Filed under', { exact: true })).toHaveValue('m');
  await expect(filedUnder.getByLabel('Filed under, level 2')).toHaveValue('m-al');
  await add.getByLabel('Total paid (USD)').fill('108');
  await shot(page, '03-add-stock-size');
  await add.getByRole('button', { name: 'Add stock' }).click();
  await expect(add).toContainText('Added 3 pieces of 6061-T6 round, each Ø 1.000 × 36.000 in (Ø 25.40 × 914.40 mm)');
  await shot(page, '04-stock-added');
  await add.getByRole('button', { name: 'Open item' }).click();
  await expect(page.getByTestId('item-size')).toHaveText('Each Ø 1.000 × 36.000 in (Ø 25.40 × 914.40 mm)');
  await expect(page.getByTestId('item-qty')).toHaveText('3 pieces');
  await expect(page.getByTestId('item-code')).toHaveText(/^M00001 · \d\dMAL · LT1$/);
  await shot(page, '05-stock-item', true);

  // Using raw stock whole asks how many pieces, not how much.
  await page.getByRole('button', { name: 'Use whole', exact: true }).click();
  const whole = page.getByRole('dialog');
  await expect(whole.getByRole('heading')).toHaveText(/^Use whole: /);
  await expect(whole.getByLabel('How many were used whole')).toBeVisible();
  await expect(whole).toContainText('There are 3 pieces in this item.');
  await expect(whole.getByRole('button', { name: 'All 3' })).toBeVisible();
  await expect(whole.getByRole('button', { name: 'Use whole', exact: true })).toBeVisible();
  await shot(page, '05b-use-whole');
  await whole.getByRole('button', { name: 'Close' }).click();
  await expect(whole).toHaveCount(0);

  // Cut 4 in off one: a bar is cut across, so it's one length; the drawing shows used, left
  // and the cut, with sizes; the dialog says the piece cut off is used.
  const lotUrl = page.url();
  await page.getByRole('button', { name: 'Cut', exact: true }).click();
  const cut = page.getByRole('dialog');
  await expect(cut.getByRole('heading')).toHaveText(/^Cut: /);
  // Nothing is chosen to start with: use it, use it in a run, or keep both.
  const what = cut.getByRole('group', { name: 'The piece cut off' });
  for (const name of ['Use it', 'Use it in a run', 'Keep both pieces']) await expect(what.getByRole('button', { name, exact: true })).toHaveAttribute('aria-pressed', 'false');
  await expect(cut.getByTestId('cut-what')).toContainText('Choose what happens to the piece you cut off');
  await what.getByRole('button', { name: 'Use it', exact: true }).click();
  await expect(cut).toContainText('The piece you cut off is used up');
  const blank = cut.getByRole('group', { name: 'Cut off', exact: true });
  await expect(blank.getByLabel('Diameter')).toHaveCount(0);
  await blank.getByLabel('Length to cut off').fill('4');
  await expect(cut.getByTestId('cut-used')).toContainText('Ø 1.000 × 4.000 in');
  const drawing = cut.getByRole('img', { name: 'Cut drawing' });
  await expect(drawing.locator('[data-kind="used"]')).toHaveCount(1);
  await expect(drawing.locator('[data-kind="rest"]')).toHaveCount(1);
  await expect(drawing.locator('[data-kind="plane"]')).toHaveCount(1);
  await expect(drawing.locator('[data-dim="used"]')).toHaveText('4.000 in');
  await expect(drawing.locator('[data-dim="rest"]')).toHaveText('31.875 in');
  await expect(cut.getByTestId('cut-rest')).toHaveText('Ø 1.000 × 31.875 in (Ø 25.40 × 809.63 mm), a new piece with its own label');
  await shot(page, '06-cut-dialog');
  expect(await noSideScroll(page)).toBe(true);
  // Too long: says so, and the button stays off.
  await blank.getByLabel('Length to cut off').fill('40');
  await expect(cut.getByRole('alert')).toContainText('longer than the piece');
  await expect(cut.getByRole('button', { name: 'Cut and use' })).toBeDisabled();
  await shot(page, '07-cut-too-big');
  await blank.getByLabel('Length to cut off').fill('4');
  await cut.getByLabel('What it’s for').fill('Nozzle holder');
  await cut.getByRole('button', { name: 'Cut and use' }).click();
  // RAW-06: what's left of one of several is a new piece, which opens, asking for its label.
  await expect(page).toHaveURL(/\/stock\/[^/?]+\?cut=1$/);
  await expect(page.getByTestId('item-code')).toHaveText(/^M00001 · \d\dMAL · LT1-1$/);
  await expect(page.getByTestId('item-size')).toContainText('Ø 1.000 × 31.875 in');
  await shot(page, '08-cut-done');
  await page.getByTestId('offcut-note').getByRole('button', { name: 'Print label' }).click();
  await expect(page.getByRole('dialog').filter({ hasText: 'Label size' })).toContainText('LT1-1');
  await page.keyboard.press('Escape');
  await page.goto(lotUrl);
  await expect(page.getByTestId('item-qty')).toHaveText('2 pieces');

  // The part's stock lists both, with sizes; Find a size shows only pieces that fit.
  const part = (await api(page, 'GET', inv('parts?kind=raw'))).body;
  const partId = (part.parts ?? part)[0].id;
  await page.goto(`/w/${ws}/parts/${partId}`);
  await expect(page.getByTestId('piece-size')).toHaveCount(2);
  await page.getByRole('button', { name: 'Find a size' }).click();
  const find = page.getByRole('group', { name: 'What you need to cut', exact: true });
  // The unit switch is remembered: mm now, and it stays mm on the next form.
  await find.getByRole('button', { name: 'mm' }).click();
  await find.getByLabel('Length').fill('850');
  await find.getByLabel('Diameter').fill('20');
  await page.getByRole('button', { name: 'Find pieces' }).click();
  await expect(page.getByTestId('fits')).toContainText('Pieces that fit');
  await expect(page.locator('.stock-items li')).toHaveCount(1);
  await expect(page.locator('.stock-items li')).toContainText('LT1');
  await expect(page.locator('.stock-items li')).toContainText('1 per piece');
  await shot(page, '09-find-a-size', true);
  expect(await page.evaluate(() => localStorage.getItem('procedures.lenUnit'))).toBe('mm');
  expect(await noSideScroll(page)).toBe(true);
});

test('raw_05 a block is cut across one side: the piece cut off keeps the whole cross-section', async ({ page }) => {
  await page.goto('/');
  const email = `rawblock-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Block bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), { level_widths: [1], categories: [{ id: 'm', parent_id: null, code: 'M', name: 'Material' }] });
  const year = (await api(page, 'GET', inv('tree'))).body.tree.year;
  const bar = (await api(page, 'POST', inv('parts'), { kind: 'raw', name: '6061 bar', category_id: 'm', form: 'count', tracking: 'lot', shape: 'block' })).body.part;
  // One 4 × 2 × 1 in piece.
  const item = (await api(page, 'POST', inv('stock'), { part_id: bar.id, qty: '1', location_id: 'root', size: { shape: 'block', l: '101.6', w: '50.8', h: '25.4' }, filed: { year, category_id: 'm', reserved: false } })).body.items[0];
  await page.goto(`/w/${ws}/stock/${item.id}`);
  await page.getByRole('button', { name: 'Cut', exact: true }).click();
  const cut = page.getByRole('dialog');
  // Across the longest side to start with: 0.5 in off it is a 0.5 × 2 × 1 slab, leaving 3.375.
  const across = cut.getByRole('group', { name: 'Cut across' });
  await expect(across.getByRole('button', { name: 'the 4.000 in side' })).toHaveAttribute('aria-pressed', 'true');
  await cut.getByRole('group', { name: 'The piece cut off' }).getByRole('button', { name: 'Use it', exact: true }).click();
  await cut.getByRole('group', { name: 'Cut off', exact: true }).getByLabel('Length to cut off').fill('1/2');
  await expect(cut.getByTestId('cut-used')).toContainText('0.500 × 2.000 × 1.000 in');
  await expect(cut.getByTestId('cut-rest')).toContainText('3.375 × 2.000 × 1.000 in');
  await shot(page, '06b-cut-block');
  // Across the 1 in side instead: a 4 × 2 × 0.5 slice, leaving 0.375.
  await across.getByRole('button', { name: 'the 1.000 in side' }).click();
  await expect(cut.getByTestId('cut-used')).toContainText('4.000 × 2.000 × 0.500 in');
  await expect(cut.getByTestId('cut-rest')).toContainText('4.000 × 2.000 × 0.375 in');
  await cut.getByLabel('What it’s for').fill('Fin can plate');
  await cut.getByRole('button', { name: 'Cut and use' }).click();
  // The only piece: what's left is still it, and the page stays.
  await expect(cut.getByTestId('cut-done')).toContainText('What’s left is still LT1: 4.000 × 2.000 × 0.375 in');
  await expect(page).toHaveURL(new RegExp(`/stock/${item.id}$`));
  await cut.getByRole('button', { name: 'Done' }).click();

  // RAW-14: or keep both pieces: no reason asked, and the piece cut off opens for its label.
  await page.getByRole('button', { name: 'Cut', exact: true }).click();
  await cut.getByRole('group', { name: 'The piece cut off' }).getByRole('button', { name: 'Keep both pieces' }).click();
  await expect(cut.getByTestId('cut-what')).toContainText('both pieces stay in stock');
  await expect(cut.getByLabel('What it’s for')).toHaveCount(0);
  await cut.getByRole('group', { name: 'Cut off', exact: true }).getByLabel('Length to cut off').fill('1');
  await expect(cut.getByTestId('cut-used')).toContainText('1.000 × 2.000 × 0.375 in');
  await expect(cut.getByTestId('cut-rest')).toContainText('2.875 × 2.000 × 0.375 in');
  await shot(page, '06c-cut-keep-both');
  await cut.getByRole('button', { name: 'Cut in two' }).click();
  await expect(page).toHaveURL(/\/stock\/[^/?]+\?cut=kept$/);
  await expect(page.getByTestId('item-code')).toHaveText(/LT1-1$/);
  await expect(page.getByTestId('offcut-note')).toContainText('Cut off and kept');
  await shot(page, '06d-kept-piece');
  await page.goto(`/w/${ws}/stock/${item.id}`);
  await expect(page.getByTestId('item-size')).toContainText('2.875 × 2.000 × 0.375 in');
});

test('raw_15 a liquid is a raw material: measured in grams, its lots filed', async ({ page }) => {
  await page.goto('/');
  const email = `liquid-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Layup bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'c', parent_id: null, code: 'C', name: 'Composites' },
      { id: 'c-rs', parent_id: 'c', code: 'RS', name: 'Resins' },
    ],
  });

  // PART-02: a catalog part is counted; a bought liquid is a raw material instead.
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  const dlg = page.getByRole('dialog');
  await dlg.getByRole('button', { name: 'Catalog' }).click();
  await expect(dlg.getByRole('group', { name: 'Unit form' })).toHaveCount(0);
  await expect(dlg).toContainText('A liquid you buy is a raw material.');
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await dlg.getByLabel('Name').fill('Laminating epoxy');
  await dlg.getByRole('button', { name: /Liquid/ }).click();
  await expect(dlg).toContainText('measured by mass (grams)');
  await dlg.getByLabel('Density (g/mL)').fill('1.15');
  await dlg.getByLabel('Stock filed under (optional)', { exact: true }).selectOption('c');
  await dlg.getByLabel('Stock filed under (optional), level 2').selectOption('c-rs');
  expect(await noSideScroll(page)).toBe(true);
  await shot(page, '15a-new-liquid');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.locator('.tag', { hasText: 'Raw material' })).toBeVisible();
  await expect(page.getByTestId('piece-category')).toContainText(/\d\dCRS Composites › Resins/);
  await shot(page, '15b-liquid-part', true);

  // RAW-15: its stock is a lot in grams, filed under its default.
  await page.getByRole('button', { name: 'Add stock' }).click();
  const add = page.getByRole('dialog');
  await expect(add.getByRole('group', { name: 'Size of each piece' })).toHaveCount(0);
  await expect(add.getByRole('group', { name: 'Filed under' }).getByLabel('Filed under, level 2')).toHaveValue('c-rs');
  // Each container is its own lot (RAW-15, 2026-12-16).
  await expect(add.getByTestId('containers')).toHaveValue('1');
  await add.getByLabel('Each container holds').fill('500');
  await shot(page, '15c-add-liquid');
  await add.getByRole('button', { name: 'Add stock' }).click();
  await expect(add).toContainText('Added 500 g of Laminating epoxy');
  await add.getByRole('button', { name: 'Open item' }).click();
  await expect(page.getByTestId('item-code')).toHaveText(/^M00001 · \d\dCRS · LT1$/);
  await expect(page.getByTestId('item-filed')).toContainText('Composites › Resins');
  await shot(page, '15d-liquid-lot', true);

  // RAW-17: 3D printer filament is its own choice beside Liquid: counted in spools, untracked
  // unless it's flight-critical (2026-12-16).
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  await dlg.getByRole('button', { name: 'Raw material' }).click();
  await dlg.getByLabel('Name').fill('PLA 1.75 mm black');
  await dlg.getByRole('group', { name: 'Shape' }).getByRole('button', { name: /Filament/ }).click();
  await expect(dlg).toContainText('Tracked by quantity only, unless it’s for flight-critical parts');
  await dlg.getByLabel('Grams per meter (g/m)').fill('2.98');
  await shot(page, '15e-new-filament');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.locator('.tag', { hasText: 'Raw material' })).toBeVisible();
  await page.getByRole('button', { name: 'Add stock' }).click();
  await expect(add.getByRole('group', { name: 'Size of each piece' })).toHaveCount(0);
  await add.getByRole('group', { name: 'Filed under' }).getByLabel('Filed under', { exact: true }).selectOption('c');
  await add.getByLabel('Quantity').fill('1');
  await add.getByRole('button', { name: 'Add stock' }).click();
  await expect(add).toContainText('Added 1 spool (1 kg) of PLA 1.75 mm black');
});
