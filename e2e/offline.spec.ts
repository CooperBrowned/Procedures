import { expect, test } from '@playwright/test';

// OFF-01/02: once the app has been opened online, it opens again with no connection, even after
// the tab was closed, from the service worker's copy. Needs a trusted origin: browsers don't run
// service workers on sites with certificate errors, so this runs on localhost.
test.use({ serviceWorkers: 'allow' });

test('off_01 the app reopens offline after the tab was closed', async ({ context, browserName }) => {
  test.skip(browserName !== 'chromium', 'offline emulation of service workers is reliable in Chromium');
  const page = await context.newPage();
  await page.goto('/');
  const email = `offline-${test.info().project.name}@example.test`;
  await page.evaluate(
    (email) => fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Offline Tester' }) }),
    email,
  );
  // Create something to see offline, and open it once while online.
  const id = await page.evaluate(async () => (await (await fetch('/api/procedures', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title: 'Offline check' }) })).json()).id);
  await page.goto('/');
  await page.getByRole('navigation', { name: 'Workspace' }).getByRole('link', { name: 'Procedures' }).click();
  await expect(page.getByText('Offline check')).toBeVisible();
  await page.goto(`/p/${id}`);
  await expect(page.getByRole('heading', { name: 'Offline check' })).toBeVisible();
  // The service worker has installed and taken control.
  await page.waitForFunction(async () => !!(await navigator.serviceWorker.ready).active && !!navigator.serviceWorker.controller, null, { timeout: 30_000 });

  await context.setOffline(true);
  await page.close();

  const again = await context.newPage();
  await again.goto('/');
  await expect(again.getByRole('heading', { name: 'Personal' })).toBeVisible();
  await expect(again.getByText('Offline', { exact: true })).toBeVisible();
  // Home lists it under Recent (UI-09), from this device's copy while offline.
  await expect(again.locator('ul.recent').getByRole('link', { name: /^Offline check Procedure/ })).toBeVisible();
  await again.goto(`/p/${id}`);
  await expect(again.getByRole('heading', { name: 'Offline check' })).toBeVisible();
});
