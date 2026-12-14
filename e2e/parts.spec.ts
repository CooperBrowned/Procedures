import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Browser, type Page } from '@playwright/test';

// M13: set up categories, create a designed part, edit it while a teammate watches live, lock
// Rev A. Axe checks on the categories, parts and part pages (UI-05).

async function user(browser: Browser, who: string): Promise<{ page: Page; email: string }> {
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  const email = `${who}-${test.info().project.name}-${Date.now()}@example.test`;
  await page.goto('/');
  const status = await page.evaluate(
    async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: email.split('-')[0] }) })).status,
    email,
  );
  expect(status).toBe(200);
  return { page, email };
}

async function axe(page: Page) {
  const r = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  expect(r.violations.map((v) => `${v.id} ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([]);
}

test('part_22 categories, a designed part, live editing and locking', async ({ browser }) => {
  const { page: admin } = await user(browser, 'pa');
  const { page: mate, email: mateEmail } = await user(browser, 'pb');

  // A workspace with the teammate as an editor.
  await admin.goto('/w');
  await admin.getByRole('button', { name: 'New workspace' }).click();
  await admin.getByLabel('Name').fill('Avionics bench');
  await admin.getByRole('button', { name: 'Create' }).click();
  await expect(admin.getByRole('heading', { name: 'Avionics bench' })).toBeVisible();
  const wsId = new URL(admin.url()).pathname.split('/')[2];
  const added = await admin.evaluate(
    async ([ws, email]) => (await fetch(`/api/workspaces/${ws}/members`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, role: 'editor' }) })).status,
    [wsId, mateEmail],
  );
  expect(added).toBe(200);

  // Categories: L › AV.
  await admin.getByRole('link', { name: 'Parts' }).click();
  await expect(admin.getByRole('heading', { name: 'Parts' })).toBeVisible();
  await admin.goto(`/w/${wsId}/categories`);
  await admin.getByRole('button', { name: 'Add top-level category' }).click();
  let cat = admin.getByRole('dialog', { name: 'Add a top-level category' });
  await cat.getByLabel('Code').fill('L');
  await cat.getByLabel('Name', { exact: true }).fill('Launch vehicle');
  await cat.getByRole('button', { name: 'Add' }).click();
  await admin.getByRole('button', { name: 'Actions for Launch vehicle' }).click();
  await admin.getByRole('menuitem', { name: 'Add sub-category…' }).click();
  cat = admin.getByRole('dialog', { name: 'Add a sub-category to Launch vehicle' });
  await cat.getByLabel('Code').fill('AV');
  await cat.getByLabel('Name').fill('Avionics');
  await cat.getByRole('button', { name: 'Add' }).click();
  await expect(admin.locator('.cat-tree.card').getByText('Avionics')).toBeVisible();
  // Its edit dialog has its code and name.
  await admin.getByRole('button', { name: 'Actions for Avionics' }).click();
  await admin.getByRole('menuitem', { name: 'Edit code and name…' }).click();
  await expect(admin.getByRole('dialog').getByLabel('Code')).toHaveValue('AV');
  await axe(admin);
  await admin.keyboard.press('Escape');

  // A designed part; the IPN is shown before it's created.
  await admin.goto(`/w/${wsId}/parts`);
  await admin.getByRole('button', { name: 'New part' }).first().click();
  const dlg = admin.getByRole('dialog');
  await dlg.getByLabel('Name').fill('Flight computer');
  await dlg.getByRole('combobox', { name: 'Category', exact: true }).selectOption({ label: 'L · Launch vehicle' });
  await dlg.getByRole('combobox', { name: 'Category, level 2' }).selectOption({ label: 'AV · Avionics' });
  // Kind has no default: creating without choosing one is refused.
  await expect(dlg.getByRole('button', { name: 'Designed' })).toHaveAttribute('aria-pressed', 'false');
  await expect(dlg.getByRole('button', { name: 'Catalogue' })).toHaveAttribute('aria-pressed', 'false');
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(dlg.getByText('Choose Designed, Catalogue, Raw material or Recipe.')).toBeVisible();
  await dlg.getByRole('button', { name: 'Designed' }).click();
  await expect(admin.getByText(/Will be S_00001_A · \d\dLAV/)).toBeVisible();
  await admin.getByRole('button', { name: 'Create' }).click();
  await expect(admin.getByRole('heading', { name: 'Flight computer' })).toBeVisible();
  await expect(admin.getByTestId('ipn')).toHaveText('S_00001_A');
  await expect(admin.getByTestId('part-category')).toHaveText(/^\s*· \d\dLAV$/);
  const partPath = new URL(admin.url()).pathname;
  await axe(admin);

  // The teammate opens it; they see the admin typing in Notes and then the saved text.
  await mate.goto(partPath);
  await expect(mate.getByRole('heading', { name: 'Flight computer' })).toBeVisible();
  await mate.getByRole('button', { name: 'Edit', exact: true }).click();
  await admin.getByRole('button', { name: 'Edit', exact: true }).click();
  await admin.getByLabel('Notes').click();
  await admin.keyboard.type('Conformal coat after test');
  await expect(mate.getByText(/is editing/)).toBeVisible();
  await expect(mate.getByLabel('Notes')).toHaveValue('Conformal coat after test');
  await admin.getByLabel('Name').click(); // blur saves the notes
  await mate.getByRole('button', { name: 'Done editing' }).click();
  await expect(mate.getByText('Conformal coat after test')).toBeVisible();

  // A section's own Edit button turns on editing with that section's field focused.
  await admin.getByRole('button', { name: 'Done editing' }).click();
  await admin.getByRole('button', { name: 'Edit notes' }).click();
  await expect(admin.getByLabel('Notes')).toBeFocused();

  // Lock Rev A: final.
  await admin.getByRole('button', { name: 'Done editing' }).click();
  await admin.getByRole('button', { name: 'Lock Rev A' }).first().click();
  await admin.getByRole('dialog').getByLabel('I understand Rev A can never be edited again').check();
  await admin.getByRole('dialog').getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(admin.getByText('Locked', { exact: true })).toBeVisible();
  await expect(mate.getByText('Locked', { exact: true })).toBeVisible();

  // Listed, and found by bare number.
  await admin.goto(`/w/${wsId}/parts?q=1`);
  await expect(admin.getByRole('link', { name: /Flight computer/ })).toBeVisible();
  await axe(admin);

  // IPN-06: with a part filed in L › AV, both codes and names can change (part numbers don't
  // hold them), but neither category can be removed.
  await admin.goto(`/w/${wsId}/categories`);
  await admin.getByRole('button', { name: 'Actions for Launch vehicle' }).click();
  await expect(admin.getByRole('menuitem', { name: 'Remove…' })).toHaveCount(0);
  await admin.getByRole('menuitem', { name: 'Edit code and name…' }).click();
  const ren = admin.getByRole('dialog', { name: 'Edit category' });
  await expect(ren.getByLabel('Code')).toBeEnabled();
  await ren.getByLabel('Name', { exact: true }).fill('Launch vehicles');
  await ren.getByRole('button', { name: 'Save' }).click();
  await expect(admin.locator('.cat-tree.card')).toContainText('Launch vehicles');
  await admin.getByRole('button', { name: 'Actions for Launch vehicles' }).click();
  await admin.getByRole('menuitem', { name: 'Edit code and name…' }).click();
  await admin.getByRole('dialog', { name: 'Edit category' }).getByLabel('Name', { exact: true }).fill('Launch vehicle');
  await admin.getByRole('dialog', { name: 'Edit category' }).getByRole('button', { name: 'Save' }).click();
  await expect(admin.getByRole('dialog')).toHaveCount(0);

  // Browse by category (find-a-part.md): drill down, breadcrumbs back up, recently opened.
  await admin.goto(`/w/${wsId}/parts`);
  await expect(admin.getByRole('link', { name: /Flight computer/ }).first()).toBeVisible();
  const cats = admin.getByRole('list', { name: 'Categories' });
  await cats.getByRole('link', { name: /Launch vehicle/ }).click();
  await cats.getByRole('link', { name: /Avionics.*1 part/ }).click();
  await expect(admin.getByRole('navigation', { name: 'Category' })).toContainText('Avionics');
  await expect(admin.getByRole('list', { name: 'Parts' }).getByRole('link', { name: /Flight computer/ })).toBeVisible();
  // Back (or a swipe back) goes up one level at a time, not out of Parts.
  await admin.goBack();
  await expect(admin.getByRole('navigation', { name: 'Category' }).locator('[aria-current="page"]')).toHaveText('Launch vehicle');
  await expect(cats.getByRole('link', { name: /Avionics/ })).toBeVisible();
  await admin.goBack();
  await expect(admin.getByRole('navigation', { name: 'Category' })).toHaveCount(0);
  await expect(cats.getByRole('link', { name: /Launch vehicle/ })).toBeVisible();
  await admin.goForward();
  await admin.goForward();
  await expect(admin.getByRole('navigation', { name: 'Category' })).toContainText('Avionics');
  await admin.getByRole('navigation', { name: 'Category' }).getByRole('link', { name: 'All parts' }).click();
  await expect(admin.getByRole('heading', { name: 'All parts' })).toBeVisible();
  await axe(admin);
});

test('part_09 a catalogue part with a supplier; the part-number diagram (IPN-10, IPN-12, PART-11)', async ({ browser }) => {
  const { page } = await user(browser, 'pc');
  await page.goto('/w');
  await page.getByRole('button', { name: 'New workspace' }).click();
  await page.getByLabel('Name').fill('Ground support');
  await page.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByRole('heading', { name: 'Ground support' })).toBeVisible();
  const wsId = new URL(page.url()).pathname.split('/')[2];
  const tree = await page.evaluate(
    async (ws) =>
      (
        await fetch(`/api/workspaces/${ws}/inv/tree`, {
          method: 'PUT',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            level_widths: [1, 2],
            categories: [
              { id: 'g', parent_id: null, code: 'G', name: 'Ground' },
              { id: 'g-tl', parent_id: 'g', code: 'TL', name: 'Tools' },
              { id: 'g-ch', parent_id: 'g', code: 'CH', name: 'Chemicals' },
            ],
          }),
        })
      ).status,
    wsId,
  );
  expect(tree).toBe(200);

  // The diagram reads the tree.
  await page.goto(`/w/${wsId}/categories`);
  const diagram = page.getByRole('img', { name: /How to read Ground support’s part numbers/ });
  await expect(diagram).toBeVisible();
  await expect(page.locator('.decoder svg text', { hasText: /^Tools$/ })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Download SVG' })).toBeVisible();

  // Cascading category dropdowns: the second level appears after the first.
  await page.goto(`/w/${wsId}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  const dlg = page.getByRole('dialog');
  await dlg.getByRole('button', { name: 'Catalogue' }).click();
  await dlg.getByLabel('Name').fill('Rivet nut M4');
  await expect(dlg.getByRole('combobox', { name: 'Category, level 2' })).toHaveCount(0);
  await dlg.getByRole('combobox', { name: 'Category', exact: true }).selectOption({ label: 'G · Ground' });
  await dlg.getByRole('combobox', { name: 'Category, level 2' }).selectOption({ label: 'CH · Chemicals' });
  await expect(dlg.getByText(/Will be C_00001 · \d\dGCH$/)).toBeVisible();
  // PART-02: a catalogue part is counted: no unit form to choose.
  await expect(dlg.getByRole('group', { name: 'Unit form' })).toHaveCount(0);
  await dlg.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByRole('heading', { name: 'Rivet nut M4' })).toBeVisible();

  // A supplier listing sets the estimated price each.
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await page.getByRole('button', { name: 'Edit suppliers' }).click();
  const sup = page.getByRole('dialog');
  await sup.getByRole('button', { name: 'Add a supplier' }).click();
  await sup.getByLabel('Supplier').fill('Resin Co');
  await sup.getByLabel('Pack size').fill('200');
  await sup.getByLabel('Price per pack').fill('18.40');
  await sup.getByRole('button', { name: 'Save suppliers' }).click();
  await expect(sup).toHaveCount(0);
  await page.getByRole('button', { name: 'Done editing' }).click();
  await expect(page.getByText('$0.092 per ea')).toBeVisible();
  await expect(page.getByText('Resin Co')).toBeVisible();
  await axe(page);

  // Copy asks first: nothing is created (no number used) until Create (copy-a-part.md).
  await page.getByRole('button', { name: 'More actions' }).first().click();
  await page.getByRole('menuitem', { name: 'Copy to a new part' }).click();
  const copy = page.getByRole('dialog');
  await expect(copy.getByLabel('Name')).toHaveValue('Copy of Rivet nut M4');
  await expect(copy.getByText(/Will be C_00002 · \d\dGCH$/)).toBeVisible();
  await copy.getByLabel('Name').fill('Rivet nut M5');
  await copy.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByRole('heading', { name: 'Rivet nut M5' })).toBeVisible();

  // New part remembers the category (never the kind), and takes a supplier for a catalogue part.
  await page.goto(`/w/${wsId}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  const again = page.getByRole('dialog');
  await expect(again.getByRole('button', { name: 'Catalogue' })).toHaveAttribute('aria-pressed', 'false');
  await again.getByRole('button', { name: 'Catalogue' }).click();
  await expect(again.getByText(/Will be C_00003 · \d\dGCH$/)).toBeVisible();
  await again.getByLabel('Name').fill('Rivet nut M6');
  await again.getByLabel('Supplier').fill('Glue Barn');
  await again.getByLabel('Price (USD)').fill('12');
  await again.getByLabel('For a pack of').fill('100');
  await again.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByRole('heading', { name: 'Rivet nut M6' })).toBeVisible();
  await expect(page.getByText('Glue Barn')).toBeVisible();
  await expect(page.getByText('$0.12 per ea')).toBeVisible();
});
