import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

// M19, UI-01/04/05: every inventory page passes axe WCAG 2.1 AA in light and dark, at phone and
// desktop widths, with real content on it (a BOM, lots, serials, a nested location, history).

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

test('ui_05 inventory pages pass axe in light and dark', async ({ page }) => {
  test.setTimeout(240_000);
  await page.goto('/');
  const email = `a11y-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Accessible shop' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical', param_templates: [{ name: 'Voltage', unit: 'V' }] },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
    ],
  });
  const cell = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: '18650 cell', category_id: 'e-pw', form: 'count', tracking: 'lot', mpn: 'INR18650-35E', min_qty: '20' })).body.part;
  let pack = (await api(page, 'POST', inv('parts'), { kind: 'designed', name: 'Battery pack', category_id: 'e-pw', form: 'count', tracking: 'serial' })).body.part;
  await api(page, 'PUT', inv(`parts/${pack.id}/revisions/${pack.revisions[0].id}/bom`), { lines: [{ child_part_id: cell.id, qty: '4', ref_des: 'B1-B4' }] });
  pack = (await api(page, 'POST', inv(`parts/${pack.id}/revisions/${pack.revisions[0].id}/lock`))).body.part;
  const shelf = (await api(page, 'POST', inv('locations'), { name: 'Shelf B' })).body.location;
  await api(page, 'POST', inv('locations'), { name: 'Bin 1', parent_id: shelf.id });
  const lot = (await api(page, 'POST', inv('stock'), { part_id: cell.id, qty: '12', location_id: shelf.id, total_paid: '30' })).body.items[0];
  const sn = (await api(page, 'POST', inv('stock'), { part_id: pack.id, qty: '1', location_id: 'root' })).body.items[0];
  await api(page, 'POST', inv(`stock/${lot.id}/use-up`), { qty: '2', reason: 'Testing' });

  const paths = [
    `/w/${ws}`,
    `/w/${ws}/members`,
    `/w/${ws}/parts`,
    `/w/${ws}/parts/${pack.id}`,
    `/w/${ws}/parts/${cell.id}`,
    `/w/${ws}/categories`,
    `/w/${ws}/stock`,
    `/w/${ws}/stock/${lot.id}`,
    `/w/${ws}/stock/${sn.id}`,
    `/w/${ws}/locations?at=${shelf.id}`,
    `/w/${ws}/low-stock`,
    '/search?q=cell',
  ];
  const problems: string[] = [];
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    for (const path of paths) {
      await page.goto(path);
      await page.waitForLoadState('networkidle');
      await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running'));
      const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).exclude('.toasts').analyze();
      problems.push(...results.violations.map((v) => `${colorScheme} ${path}: ${v.id} (${v.impact}) ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`));
      // UI-02: touch targets at least 44×44 on the phone.
      if (colorScheme === 'light' && test.info().project.name.includes('phone')) {
        const small = await page.evaluate(() =>
          [...document.querySelectorAll<HTMLElement>('button, .button, select, input:not([type=hidden]):not([type=checkbox]):not([type=radio]), summary')]
            .filter((e) => e.offsetParent !== null && !e.classList.contains('sr-only') && !e.closest('[inert], .toasts'))
            .map((e) => ({ e, r: e.getBoundingClientRect() }))
            .filter(({ r }) => r.width > 0 && (r.height < 43.5 || r.width < 43.5))
            .map(({ e, r }) => `${e.tagName.toLowerCase()}${e.className ? '.' + String(e.className).split(' ').join('.') : ''} "${(e.textContent ?? '').trim().slice(0, 30)}" ${Math.round(r.width)}×${Math.round(r.height)}`),
        );
        problems.push(...small.map((s) => `touch ${path}: ${s}`));
      }
    }
  }
  expect(problems).toEqual([]);
});
