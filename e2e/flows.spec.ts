import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// The whole life of a procedure, as a person would do it, on each browser and screen size:
// write it, lock it, run it, finish the run. Then accessibility checks of every page (UI-05)
// and the run page's load time (NFR-02).

test.describe.configure({ mode: 'serial' });

let procedurePath = '';
let runPath = '';

// The Procedures tab of the current workspace (docs/ui-flows/navigation.md §3).
async function openProcedures(page: Page) {
  await page.getByRole('navigation', { name: 'Workspace' }).getByRole('link', { name: 'Procedures' }).click();
  await expect(page.getByRole('heading', { name: 'Procedures', exact: true })).toBeVisible();
}

async function signIn(page: Page, who: string) {
  await page.goto('/');
  const email = `${who}-${test.info().project.name}@example.test`;
  const status = await page.evaluate(
    async ([email, name]) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name }) })).status,
    [email, 'E2E Tester'],
  );
  expect(status).toBe(200);
  await page.goto('/');
  // §5: a signed-in person lands on their workspace's Home.
  await expect(page).toHaveURL(/\/w\/[^/]+$/);
}

test('ui_01 write, lock and run a procedure', async ({ page }) => {
  await signIn(page, 'author');

  // Create: from the Procedures tab (docs/ui-flows/procedures/create-procedure.md).
  await openProcedures(page);
  await page.getByRole('button', { name: 'New procedure' }).click();
  await page.getByLabel('Title').fill('Seal check');
  await page.getByRole('button', { name: 'Create' }).click();
  await expect(page).toHaveURL(/\/p\/[^/]+\/rev\/A$/);
  procedurePath = new URL(page.url()).pathname.replace(/\/rev\/A$/, '');
  await expect(page.getByText('All changes saved')).toBeVisible();

  // Two steps; focus moves into each new title, and into each new verification's label.
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.keyboard.type('Check the seal');
  await page.getByLabel('Add a verification').first().selectOption({ label: 'Checkbox' });
  await page.keyboard.type('Seal intact');

  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.keyboard.type('Record pressure');
  await page.getByLabel('Add a verification').last().selectOption({ label: 'Number' });
  await page.keyboard.type('Pressure');
  await expect(page.getByText('All changes saved')).toBeVisible();

  // Lock (REV-04: the acknowledgment is required).
  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  const confirm = page.getByRole('dialog');
  await confirm.getByLabel('I understand Rev A can never be edited again').check();
  await confirm.getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(page.getByText('Locked', { exact: true }).first()).toBeVisible();

  // Start a run.
  await page.getByRole('button', { name: 'Start run' }).first().click();
  await page.getByRole('dialog').getByRole('button', { name: 'Start run' }).click();
  await expect(page).toHaveURL(/\/r\//);
  runPath = new URL(page.url()).pathname;

  // UI-03: the step's actions stay on screen.
  const bar = page.getByRole('toolbar', { name: 'Step actions' });
  await expect(bar).toBeInViewport();

  // A comment on step 1, for whoever writes the next revision.
  await page.getByRole('button', { name: /Additional Comments/ }).click();
  await page.getByPlaceholder('Add a comment').fill('O-ring was dry, grease it first');
  await page.getByRole('button', { name: 'Comment', exact: true }).click();
  await expect(page.locator('.comment').filter({ hasText: 'O-ring was dry' })).toBeVisible();

  // UI-02: the bar's step buttons stay put whatever the middle holds (Skip and Complete, Undo,
  // Complete run or nothing), so a step someone else completes doesn't move them under a tap.
  const where = async () => {
    const at = async (name: string) => (await bar.getByRole('button', { name }).boundingBox())!;
    const [prev, next] = [await at('Previous step'), await at('Next step')];
    return [Math.round(prev.x), Math.round(next.x), Math.round(next.y)];
  };
  const before = await where();

  // Step 1: tick, complete. Step 2: type a value and complete straight away (it's sent first).
  await page.getByRole('checkbox', { name: /Seal intact/ }).click();
  await bar.getByRole('button', { name: 'Complete', exact: true }).click();
  await expect(page.getByRole('heading', { name: /Record pressure/ })).toBeVisible();
  await page.getByLabel(/Pressure/).fill('42');
  await bar.getByRole('button', { name: 'Complete', exact: true }).click();
  await expect(bar.getByRole('button', { name: 'Complete run' })).toBeVisible();
  expect(await where()).toEqual(before);

  // Everything done: Complete run is right there at the bottom.
  await bar.getByRole('button', { name: 'Complete run' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Complete run' }).click();
  await expect(page.getByRole('status').filter({ hasText: /Completed by .* read-only/ })).toBeVisible();
  await expect(bar.getByRole('button', { name: 'Complete run' })).toHaveCount(0);
  expect(await where()).toEqual(before);

  // Rev B: the step shows what was said about it in the run.
  await page.goto(procedurePath);
  await page.getByRole('button', { name: 'More actions' }).first().click();
  await page.getByRole('menuitem', { name: 'New revision' }).click();
  await expect(page).toHaveURL(/\/rev\/B$/);
  const step1 = page.locator('[data-node-id]').filter({ has: page.getByLabel('Step 1 title') }).first();
  const past = step1.getByRole('button', { name: /Comments from past runs/ });
  await expect(past).toBeVisible();
  await expect(page.getByRole('button', { name: /Comments from past runs/ })).toHaveCount(1);
  await past.click();
  const comment = step1.locator('.past-comments .comment');
  await expect(comment).toContainText('O-ring was dry, grease it first');
  await expect(comment.getByRole('link', { name: 'Rev A Run 1' })).toBeVisible();
});

test('ui_05 every page passes axe WCAG 2.1 AA checks', async ({ page }) => {
  test.skip(!procedurePath || !runPath, 'needs the flow above');
  await signIn(page, 'author');
  // UI-04/05: both color schemes meet AA.
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    for (const path of ['/', '/shared', '/search?q=Seal', procedurePath, `${procedurePath}/rev/A`, runPath, '/settings']) {
      await page.goto(path);
      await page.waitForLoadState('networkidle');
      const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
      const problems = results.violations.map((v) => `${colorScheme} ${path}: ${v.id} (${v.impact}) ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`);
      expect(problems).toEqual([]);
    }
  }
});

test('nfr_02 the run page is ready within 2 seconds', async ({ page }) => {
  test.skip(!runPath, 'needs the flow above');
  await signIn(page, 'author');
  const started = Date.now();
  await page.goto(runPath);
  await expect(page.getByRole('toolbar', { name: 'Step actions' })).toBeVisible();
  const ms = Date.now() - started;
  test.info().annotations.push({ type: 'run page ready (ms)', description: String(ms) });
  expect(ms).toBeLessThan(2_000);
});

test('edit_13 a step previewed by one person while another edits it', async ({ browser }) => {
  // The editor's changes win and show up live; what the previewer typed stays.
  const project = test.info().project.name;
  const user = async (who: string) => {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    await page.goto('/');
    await page.evaluate(
      async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: email.split('@')[0] }) })).status,
      `${who}-${project}@example.test`,
    );
    return page;
  };
  const editor = await user('editor');
  await editor.goto('/');
  await openProcedures(editor);
  await editor.getByRole('button', { name: 'New procedure' }).click();
  await editor.getByLabel('Title').fill('Shared draft');
  await editor.getByRole('button', { name: 'Create' }).click();
  await expect(editor.getByText('All changes saved')).toBeVisible();
  await editor.getByRole('button', { name: '+ Add step' }).click();
  await editor.keyboard.type('Measure');
  await editor.getByLabel('Add a verification').first().selectOption({ label: 'Number' });
  await editor.keyboard.type('Length');
  const pid = new URL(editor.url()).pathname.split('/')[2]!;
  await editor.evaluate(
    (args) => fetch(`/api/procedures/${args.pid}/shares`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ kind: 'email', email: args.email, role: 'editor' }) }),
    { pid, email: `previewer-${project}@example.test` },
  );

  const viewer = await user('previewer');
  await viewer.goto(new URL(editor.url()).pathname);
  await expect(viewer.getByText('All changes saved')).toBeVisible();
  await viewer.getByRole('button', { name: 'Preview', exact: true }).first().click();
  const preview = viewer.locator('.step-preview');
  await preview.locator('input[inputmode=decimal]').fill('12');

  await editor.locator('.vrow-label').first().fill('Length (mm)');
  await editor.getByRole('checkbox', { name: 'Max' }).check();
  await editor.keyboard.type('10');
  await editor.keyboard.press('Tab');
  await editor.getByLabel('Add a verification').first().selectOption({ label: 'Checkbox' });
  await editor.keyboard.type('Square');

  await expect(preview.locator('.vlabel', { hasText: 'Length (mm)' })).toBeVisible();
  await expect(preview.getByRole('checkbox', { name: /Square/ })).toBeVisible();
  await expect(preview.locator('input[inputmode=decimal]')).toHaveValue('12');
  await expect(preview.getByText(/Out of range/)).toBeVisible();
  await expect(editor.locator('.vrow-label').first()).toHaveValue('Length (mm)');

  // Back to Write and Preview again: a fresh start.
  await viewer.getByRole('button', { name: 'Write', exact: true }).first().click();
  await viewer.getByRole('button', { name: 'Preview', exact: true }).first().click();
  await expect(preview.locator('input[inputmode=decimal]')).toHaveValue('');
});

test('edit_21 a draft previewed as a run behaves like a run and saves nothing', async ({ page }) => {
  await signIn(page, 'previewer');
  await openProcedures(page);
  await page.getByRole('button', { name: 'New procedure' }).click();
  await page.getByLabel('Title').fill('Preview me');
  await page.getByRole('button', { name: 'Create' }).click();
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.keyboard.type('Check the seal');
  await page.getByLabel('Add a verification').first().selectOption({ label: 'Checkbox' });
  await page.keyboard.type('Seal intact');
  await expect(page.getByText('All changes saved')).toBeVisible();

  await page.getByRole('button', { name: 'Preview run' }).click();
  await expect(page.getByRole('button', { name: 'Back to editing' })).toBeVisible();
  const bar = page.getByRole('toolbar', { name: 'Step actions' });
  // The run's rules apply: the required checkbox comes first.
  await expect(bar.getByRole('button', { name: 'Complete', exact: true })).toBeDisabled();
  await page.getByRole('checkbox', { name: /Seal intact/ }).click();
  await bar.getByRole('button', { name: 'Complete', exact: true }).click();
  await expect(page.getByText('1 / 1')).toBeVisible();

  await page.getByRole('button', { name: 'Back to editing' }).click();
  await expect(page.getByRole('button', { name: 'Preview run' })).toBeVisible();
  const pid = new URL(page.url()).pathname.split('/')[2]!;
  const runs = await page.evaluate(async (id) => (await (await fetch(`/api/procedures/${id}/runs`)).json()) as unknown[], pid);
  expect(runs).toEqual([]);
});

test('exp_07 a revision exports as a printable checklist', async ({ page }) => {
  test.skip(!procedurePath, 'needs the flow above');
  await signIn(page, 'author');
  await page.goto(`${procedurePath}/rev/A`);
  await page.evaluate(() => (window.print = () => {}));
  await page.locator('.page-actions .menu-trigger').click();
  await page.getByRole('menuitem', { name: 'Export as PDF checklist' }).click();
  const sheet = page.locator('.print-root .print-sheet');
  await expect(sheet.locator('.ps-node')).toHaveCount(2);
  await expect(sheet.getByText('Check the seal')).toBeAttached();
  await expect(sheet.locator('.ps-node').first().locator('.ps-check-mark .ps-box')).toHaveCount(1);
  await expect(sheet.locator('.ps-value')).toHaveCount(1);
  // Printing shows the checklist and nothing else of the app.
  await page.emulateMedia({ media: 'print' });
  await expect(sheet).toBeVisible();
  await expect(page.locator('#app')).toBeHidden();
});

test('ws_06 make a workspace, invite by link, and the invitee joins (WS-02, WS-06)', async ({ browser }) => {
  const project = test.info().project.name;
  const user = async (who: string, personal = true) => {
    const ctx = await browser.newContext();
    const page = await ctx.newPage();
    await page.goto('/');
    await page.evaluate(
      async ([email, personal]) =>
        (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: (email as string).split('@')[0], personal }) })).status,
      [`${who}-${project}-${Date.now()}@example.test`, personal] as const,
    );
    return page;
  };
  const admin = await user('ws-admin');
  await admin.goto('/w');
  await admin.getByRole('button', { name: 'New workspace' }).click();
  await admin.getByLabel('Name').fill('Launch crew');
  await admin.getByRole('button', { name: 'Create' }).click();
  await expect(admin.getByRole('heading', { name: 'Launch crew' })).toBeVisible();
  await openProcedures(admin);
  await admin.getByRole('button', { name: 'New procedure' }).click();
  await admin.getByLabel('Title').fill('Pad checklist');
  await admin.getByRole('button', { name: 'Create' }).click();
  await expect(admin).toHaveURL(/\/rev\/A$/);
  await admin.goBack();
  await admin.getByRole('button', { name: 'More workspace pages' }).click();
  await admin.getByRole('menuitem', { name: 'Members & invite links' }).click();

  // UI-05 on the members page too.
  const axe = await new AxeBuilder({ page: admin }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  expect(axe.violations.map((v) => `${v.id} ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([]);

  await admin.getByRole('combobox', { name: /^Joins as/ }).selectOption('editor');
  await admin.getByRole('button', { name: 'Create link' }).click();
  const link = (await admin.locator('[role=status] code').textContent())!.trim();
  expect(link).toMatch(/\/join\//);

  // A team member (WS-03 v0.4): signs in without the link, so has no workspace at all and is
  // offered the invite box first, never a personal workspace by default (navigation.md §5).
  const invitee = await user('ws-invitee', false);
  await invitee.goto('/');
  await expect(invitee.getByRole('heading', { name: 'Welcome to Procedures' })).toBeVisible();
  await invitee.getByLabel('Have an invite link? Paste it here.').fill(link);
  await invitee.getByRole('button', { name: 'Open invite' }).click();
  await expect(invitee.getByText(/invited to Launch crew as an editor/)).toBeVisible();
  await invitee.getByRole('button', { name: 'Join Launch crew' }).click();
  await expect(invitee.getByRole('heading', { name: 'Launch crew' })).toBeVisible();
  await openProcedures(invitee);
  await expect(invitee.getByRole('link', { name: /Pad checklist/ })).toBeVisible();
  // Next time, "/" goes straight to the team's workspace, and the switcher shows only it.
  await invitee.goto('/');
  await expect(invitee).toHaveURL(/\/w\/[^/]+$/);
  await expect(invitee.getByRole('heading', { name: 'Launch crew' })).toBeVisible();
  await invitee.getByRole('button', { name: /Switch workspace/ }).click();
  await expect(invitee.getByRole('menuitem', { name: /Personal/ })).toHaveCount(0);
  await invitee.keyboard.press('Escape');

  // The admin sees the new member right away.
  await admin.reload();
  await expect(admin.getByText(/ws-invitee/).first()).toBeVisible();
});
