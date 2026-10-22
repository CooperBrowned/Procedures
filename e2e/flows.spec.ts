import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// The whole life of a procedure, as a person would do it, on each browser and screen size:
// write it, lock it, run it, finish the run. Then accessibility checks of every page (UI-05)
// and the run page's load time (NFR-02).

test.describe.configure({ mode: 'serial' });

let procedurePath = '';
let runPath = '';

async function signIn(page: Page, who: string) {
  await page.goto('/');
  const email = `${who}-${test.info().project.name}@example.test`;
  const status = await page.evaluate(
    async ([email, name]) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name }) })).status,
    [email, 'E2E Tester'],
  );
  expect(status).toBe(200);
  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'My Procedures' })).toBeVisible();
}

test('ui_01 write, lock and run a procedure', async ({ page }) => {
  await signIn(page, 'author');

  // Create.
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
  await page.getByLabel('Add a verification').nth(1).selectOption({ label: 'Number' });
  await page.keyboard.type('Pressure');
  await expect(page.getByText('All changes saved')).toBeVisible();

  // Lock (REV-04: the acknowledgement is required).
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

  // Step 1: tick, complete. Step 2: type a value and complete straight away (it's sent first).
  await page.getByRole('checkbox', { name: /Seal intact/ }).click();
  await bar.getByRole('button', { name: 'Complete', exact: true }).click();
  await expect(page.getByRole('heading', { name: /Record pressure/ })).toBeVisible();
  await page.getByLabel(/Pressure/).fill('42');
  await bar.getByRole('button', { name: 'Complete', exact: true }).click();

  // Everything done: Complete run is right there at the bottom.
  await bar.getByRole('button', { name: 'Complete run' }).click();
  await page.getByRole('dialog').getByRole('button', { name: 'Complete run' }).click();
  await expect(page.getByRole('status').filter({ hasText: /Completed by .* read-only/ })).toBeVisible();
});

test('ui_05 every page passes axe WCAG 2.1 AA checks', async ({ page }) => {
  test.skip(!procedurePath || !runPath, 'needs the flow above');
  await signIn(page, 'author');
  for (const path of ['/', '/shared', '/search?q=Seal', procedurePath, `${procedurePath}/rev/A`, runPath, '/settings']) {
    await page.goto(path);
    await page.waitForLoadState('networkidle');
    const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
    const problems = results.violations.map((v) => `${path}: ${v.id} (${v.impact}) ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`);
    expect(problems).toEqual([]);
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
