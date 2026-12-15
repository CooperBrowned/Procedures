import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// v0.3 BOM-09: a designed part's page shows how long one would take to build if started today:
// what's made (by which procedure, how many runs), bought (lead time) or already in stock, as a
// Gantt chart on a computer and stacked bars on a phone.

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

/** A procedure that makes `part`, `hours` a run, declared in the editor and locked. */
async function buildProcedure(page: Page, ws: string, title: string, part: string, hours: string) {
  const proc = (await api(page, 'POST', '/api/procedures', { title, workspace_id: ws })).body.id as string;
  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByText('Parts', { exact: true }).click();
  await page.getByLabel('Add something it makes').fill(part);
  await page.getByRole('option', { name: new RegExp(part) }).click();
  await page.getByLabel('Build time per run (hours)').fill(hours);
  await page.getByLabel('Build time per run (hours)').press('Tab');
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.keyboard.type('Assemble');
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: 'Lock Rev A' }).first().click();
  const confirm = page.getByRole('dialog');
  await confirm.getByLabel('I understand Rev A can never be edited again').check();
  await confirm.getByRole('button', { name: 'Lock Rev A' }).click();
  await expect(page.getByText('Locked', { exact: true }).first()).toBeVisible();
}

test('bom_09 a part page shows how long it takes to build from today', async ({ page }) => {
  test.setTimeout(120_000);
  await page.goto('/');
  const email = `timeline-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Avionics bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-av', parent_id: 'e', code: 'AV', name: 'Avionics' },
    ],
  });
  const part = async (body: Record<string, unknown>) => (await api(page, 'POST', inv('parts'), { category_id: 'e-av', form: 'count', ...body })).body.part;
  const pcb = await part({ kind: 'catalogue', name: 'Flight computer PCB', tracking: 'none' });
  await api(page, 'PATCH', inv(`parts/${pcb.id}`), { field: 'lead_days', value: '14' });
  const mcu = await part({ kind: 'catalogue', name: 'STM32 MCU', tracking: 'none' });
  await api(page, 'PATCH', inv(`parts/${mcu.id}`), { field: 'lead_days', value: '5' });
  const screw = await part({ kind: 'catalogue', name: 'M3 screw', tracking: 'none' });
  await api(page, 'POST', inv('stock'), { part_id: screw.id, qty: '100', location_id: 'root' });
  const board = await part({ kind: 'designed', name: 'Populated board', tracking: 'serial' });
  await api(page, 'PUT', inv(`parts/${board.id}/revisions/${board.revisions[0].id}/bom`), { lines: [{ child_part_id: pcb.id, qty: '1' }, { child_part_id: mcu.id, qty: '1' }] });
  await api(page, 'PATCH', inv(`parts/${board.id}`), { field: 'lead_days', value: '3' });
  await api(page, 'POST', inv(`parts/${board.id}/revisions/${board.revisions[0].id}/lock`));
  const fc = await part({ kind: 'designed', name: 'Flight computer', tracking: 'serial' });
  await api(page, 'PUT', inv(`parts/${fc.id}/revisions/${fc.revisions[0].id}/bom`), {
    lines: [
      { child_part_id: board.id, child_revision_id: board.revisions[0].id, qty: '1' },
      { child_part_id: screw.id, qty: '4' },
    ],
  });
  await api(page, 'POST', inv(`parts/${fc.id}/revisions/${fc.revisions[0].id}/lock`));
  await buildProcedure(page, ws, 'Populate the board', 'Populated board', '10');
  await buildProcedure(page, ws, 'Assemble the flight computer', 'Flight computer', '6');

  let loads = 0;
  page.on('request', (r) => r.url().includes('/build-plan') && loads++);
  await page.goto(`/w/${ws}/parts/${fc.id}`);
  // It's under "Can we build it?", for the quantity asked there; it loads when opened.
  await page.getByText('Can we build it?').click();
  const section = page.locator('.build-timeline');
  await expect(section.getByRole('heading', { name: 'Build timeline' })).toBeVisible();
  // PCB 14 days → board 3 days (its lead time beats 10 h) → assembly 1 day (6 h): 18 days.
  await expect(page.getByTestId('timeline-summary')).toContainText('18 days');
  await expect(page.getByTestId('timeline-summary')).toContainText('Hands-on16 h');
  const rows = page.getByTestId('timeline-row');
  await expect(rows).toHaveCount(5);
  await expect(rows.nth(0)).toContainText('Flight computer');
  await expect(rows.nth(0)).toContainText(/P\d{5}A × 1 run · 6 h hands-on/);
  await expect(rows.filter({ hasText: 'Flight computer PCB' })).toContainText('Buy 1 · 14 d lead time');
  await expect(rows.filter({ hasText: 'M3 screw' })).toContainText('4 in stock');
  // The longest chain: assembly, board, PCB; the MCU (5 days) and screws aren't on it.
  await expect(page.locator('.tl-row.tl-critical')).toHaveCount(3);
  await expect(rows.filter({ hasText: 'STM32 MCU' })).not.toHaveClass(/tl-critical/);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  // It loads once, and doesn't reload itself.
  await page.waitForTimeout(1500);
  expect(loads).toBe(1);
  const r = await new AxeBuilder({ page }).include('.build-timeline').withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).analyze();
  expect(r.violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.html.slice(0, 80)).join(' / ')}`)).toEqual([]);
  if (process.env.AUDIT) {
    await section.scrollIntoViewIfNeeded();
    await section.screenshot({ path: `ui-audit-shots/timeline-${test.info().project.name}.png` });
  }

  // Two: two assembly runs (12 h, 2 days), still one board run.
  await page.getByLabel('How many to build').fill('2');
  await expect(page.getByTestId('timeline-summary')).toContainText('19 days');
  // Not counting stock: the screws are bought too.
  await section.getByLabel('Use stock on hand').uncheck();
  await expect(rows.filter({ hasText: 'M3 screw' })).toContainText('Buy 8');
  await expect(section).toContainText('M3 screw has no lead time: assumed 2 weeks.');
  await expect(rows.filter({ hasText: 'M3 screw' })).toContainText('14 d lead time (assumed)');
  if (process.env.AUDIT) {
    // A long one, past what fits: the days scroll under the names.
    await api(page, 'PATCH', inv(`parts/${pcb.id}`), { field: 'lead_days', value: '75' });
    await expect(page.getByTestId('timeline-summary')).toContainText('80 days');
    await section.screenshot({ path: `ui-audit-shots/timeline-long-${test.info().project.name}.png` });
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  }
});
