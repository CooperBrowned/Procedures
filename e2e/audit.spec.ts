import { expect, test, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';

// The UI review (docs/ui-audit/README.md): a screenshot of every page and state, on desktop and
// phone, for the "what is this person trying to do, and what do they try first?" notes. Not part
// of the normal run: `AUDIT=1 npx playwright test --config e2e/playwright.config.ts audit`.
// Shots go to ui-audit-shots/ (not committed).

test.skip(!process.env.AUDIT, 'set AUDIT=1 to take the review screenshots');
test.setTimeout(600_000);

const OUT = 'ui-audit-shots';

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

async function login(page: Page, who: string, personal = false) {
  await page.goto('/');
  const email = `${who}-${test.info().project.name}-${Date.now()}@example.test`;
  const status = await page.evaluate(
    async ([email, personal]) =>
      (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Avery Lee', personal }) })).status,
    [email, personal] as const,
  );
  expect(status).toBe(200);
}

test('audit every page and state', async ({ browser }) => {
  const device = test.info().project.name.includes('phone') ? 'phone' : 'desktop';
  mkdirSync(OUT, { recursive: true });
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  let n = 0;
  const shot = async (name: string, opts: { full?: boolean } = {}) => {
    await page.waitForTimeout(250);
    await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running')).catch(() => {});
    n++;
    await page.screenshot({ path: `${OUT}/${String(n).padStart(2, '0')}-${name}-${device}.jpg`, type: 'jpeg', quality: 70, fullPage: opts.full ?? false });
  };

  // --- Getting in ---------------------------------------------------------------------------
  await page.goto('/');
  await shot('signed-out');
  await page.goto('/?signin=invite-only&return=%2Fjoin%2Fabc');
  await shot('signin-refused');
  await login(page, 'newcomer');
  await page.goto('/');
  await shot('welcome-no-workspace');

  // A workspace with real content.
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Rocket team' })).body.id as string;
  await page.goto(`/w/${ws}`);
  await shot('home-new-workspace');
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
      { id: 'e-av', parent_id: 'e', code: 'AV', name: 'Avionics' },
      { id: 's', parent_id: null, code: 'S', name: 'Structures' },
      { id: 's-fa', parent_id: 's', code: 'FA', name: 'Fasteners' },
    ],
  });
  const cells = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: '18650 cell', category_id: 'e-pw', form: 'count', tracking: 'lot', manufacturer: 'Molicel', mpn: 'P42A' })).body.part;
  const bolts = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'M3×8 socket head', category_id: 's-fa', form: 'count', tracking: 'none' })).body.part;
  const pack = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Battery pack', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body.part;
  await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Flight computer', category_id: 'e-av', form: 'count', tracking: 'serial' });
  await api(page, 'PUT', inv(`parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), { lines: [{ child_part_id: cells.id, qty: '4' }, { child_part_id: bolts.id, qty: '6' }] });
  await api(page, 'POST', inv(`parts/${pack.id}/revisions/${pack.revisions[0].id}/lock`));
  const cab = (await api(page, 'POST', inv('locations'), { name: 'Battery cabinet' })).body.location;
  await api(page, 'POST', inv('stock'), { part_id: cells.id, qty: '10', location_id: cab.id, lot: 'L0001' });
  await api(page, 'POST', inv('stock'), { part_id: bolts.id, qty: '40', location_id: 'root' });
  await api(page, 'PATCH', inv(`parts/${bolts.id}`), { field: 'min_qty', value: '50' });
  // PROC-03: one procedure already filed, so the list has a category to browse.
  await api(page, 'POST', '/api/procedures', { title: 'Arm the flight computer', workspace_id: ws, category_id: 'e-av' });

  // --- Procedures -----------------------------------------------------------------------------
  await page.goto(`/w/${ws}/procedures`);
  await shot('procedures-tab');
  await page.getByRole('button', { name: 'New procedure' }).first().click();
  await page.getByRole('dialog').getByLabel('Title').fill('Build a battery pack');
  await page.getByRole('dialog').getByLabel('Category').selectOption('e-pw');
  await shot('new-procedure-dialog');
  await page.getByRole('dialog').getByRole('button', { name: 'Create' }).click();
  await expect(page).toHaveURL(/\/rev\/A$/);
  await expect(page.getByText('All changes saved')).toBeVisible();
  const proc = /\/p\/([^/]+)\//.exec(page.url())![1]!;
  await shot('editor-empty');
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.getByLabel('Step 1 title').fill('Check the cells');
  await page.getByLabel('Step 1 instructions').fill('Measure each cell. Reject any below **3.6 V**.\n\n- Wear gloves\n- Use the bench meter');
  await page.getByLabel('Add a verification').first().selectOption({ label: 'Number' });
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.getByLabel('Step 2 title').fill('Spot-weld the pack');
  await page.getByLabel('Add a verification').first().selectOption({ label: 'Part used' });
  await expect(page.getByText('All changes saved')).toBeVisible();
  await shot('editor-step', { full: true });
  await page.getByText('Parts', { exact: true }).click();
  await page.getByLabel('Add something it makes').fill('Battery');
  await page.getByRole('option', { name: /Battery pack/ }).click();
  await expect(page.locator('.make-uses')).toContainText('18650 cell');
  await shot('editor-makes-panel', { full: true });
  await page.getByRole('button', { name: 'Preview', exact: true }).first().click();
  await shot('editor-preview');
  await page.getByRole('button', { name: 'Write', exact: true }).first().click();
  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  await shot('lock-dialog');
  await page.getByRole('dialog').getByLabel('I understand Rev A can never be edited again').check();
  await page.getByRole('dialog').getByRole('button', { name: 'Lock Rev A' }).click();
  // Step 2's Part used check has no part yet: the refusal stays on screen.
  await expect(page.getByRole('alert').filter({ hasText: 'isn’t locked yet' })).toBeVisible();
  await shot('lock-refused');
  await page.getByLabel('Stock picked for').selectOption({ label: '18650 cell (ea)' });
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  await page.getByRole('dialog').getByLabel('I understand Rev A can never be edited again').check();
  await page.getByRole('dialog').getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(page.getByText('Locked', { exact: true }).first()).toBeVisible();
  await shot('revision-locked');

  await page.goto(`/p/${proc}`);
  await shot('procedure-page');
  await page.getByRole('button', { name: 'Start run' }).first().click();
  await expect(page.getByRole('dialog').getByText(/stock for|Short for/i)).toBeVisible();
  await shot('start-run-dialog');
  await page.getByRole('dialog').getByRole('button', { name: 'Start run' }).click();
  await expect(page).toHaveURL(/\/r\//);
  await shot('run-start');
  await shot('run-start-full', { full: true });

  // --- Runs view, Home ------------------------------------------------------------------------
  // Runs is a tab of its own next to Procedures (navigation.md §3).
  const tabs = page.getByRole('navigation', { name: 'Workspace' });
  await page.goto(`/w/${ws}`);
  await tabs.getByRole('link', { name: 'Runs' }).click();
  await expect(page).toHaveURL(new RegExp(`/w/${ws}/runs$`));
  await expect(tabs.getByRole('link', { name: 'Runs' })).toHaveAttribute('aria-current', 'page');
  await expect(tabs.getByRole('link', { name: 'Procedures' })).not.toHaveAttribute('aria-current', 'page');
  await shot('runs-view');
  await page.goto(`/w/${ws}`);
  await shot('home-populated', { full: true });

  // --- Parts ----------------------------------------------------------------------------------
  await page.goto(`/w/${ws}/parts`);
  await shot('parts-tab');
  await page.getByRole('list', { name: 'Categories' }).getByRole('link', { name: /Electrical/ }).click();
  await shot('parts-category');
  await page.getByText(/^Filters/).click();
  await shot('parts-filters');
  await page.goto(`/w/${ws}/parts`);
  await page.getByRole('button', { name: 'New part' }).first().click();
  await shot('new-part-dialog');
  await page.keyboard.press('Escape');
  await page.goto(`/w/${ws}/parts/${pack.id}`);
  await shot('part-designed-locked', { full: true });
  await page.goto(`/w/${ws}/parts/${cells.id}`);
  await shot('part-catalogue', { full: true });
  await page.getByRole('button', { name: 'Edit', exact: true }).click();
  await shot('part-catalogue-editing', { full: true });
  await page.goto(`/w/${ws}/categories`);
  await shot('categories', { full: true });

  // --- Stock ----------------------------------------------------------------------------------
  await page.goto(`/w/${ws}/stock`);
  await shot('stock-tab');
  await page.getByRole('button', { name: 'Add stock' }).first().click();
  await shot('add-stock-which-part');
  await page.keyboard.press('Escape');
  const items = (await api(page, 'GET', inv(`parts/${cells.id}/stock`))).body.items;
  await page.goto(`/w/${ws}/stock/${items[0].item.id}`);
  await shot('stock-item', { full: true });
  await page.getByRole('button', { name: 'Use', exact: true }).first().click();
  await shot('stock-use-dialog');
  await page.keyboard.press('Escape');
  await page.goto(`/w/${ws}/locations`);
  await shot('locations');
  await page.goto(`/w/${ws}/low-stock`);
  await shot('low-stock');

  // --- Search, workspace, account ------------------------------------------------------------
  await page.goto('/search?q=battery');
  await shot('search');
  await page.goto(`/w/${ws}/members`);
  await shot('members');
  await page.goto(`/w/${ws}/settings`);
  await shot('workspace-settings');
  await page.goto('/settings');
  await shot('account-settings');
  await page.goto(`/w/${ws}`);
  await page.getByRole('button', { name: /^Workspace:/ }).click();
  await shot('switcher-open');
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: /^Account:/ }).click();
  await shot('account-menu');
  await page.keyboard.press('Escape');
  await page.goto('/w');
  await shot('all-workspaces');
  await ctx.close();
});
