import { defineConfig, devices } from '@playwright/test';

// UI-01..05, NFR-02, NFR-04: the main flows on a phone (360 px) and a desktop (1440 px), with axe
// checks, across Chromium, Firefox and WebKit. `npm run test:e2e` (build the web app first).
const port = Number(process.env.E2E_PORT ?? 8797);
const phone = { viewport: { width: 360, height: 780 }, isMobile: true, hasTouch: true };
const desktop = { viewport: { width: 1440, height: 900 } };

export default defineConfig({
  testDir: '.',
  timeout: 90_000,
  expect: { timeout: 10_000 },
  fullyParallel: false,
  // Files run side by side locally (about 2.4 min instead of 4.2); one at a time on CI's smaller runner.
  workers: process.env.CI ? 1 : 3,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['list'], ['html', { open: 'never' }]] : 'list',
  // A click or fill on something that never shows fails in 30 s, not at the 90 s test timeout (15 s was too tight for a run's server under 3 workers).
  // Reduced motion (the app then has no animations or transitions), so axe never measures a button
  // mid-fade or a dialog mid-rise: on CI's slower machines it caught white text on the gray a button
  // fades in from.
  use: { baseURL: `http://localhost:${port}`, trace: 'retain-on-failure', serviceWorkers: 'block', actionTimeout: 30_000, reducedMotion: 'reduce' },
  webServer: {
    command: 'node e2e/server.mjs',
    cwd: '..',
    url: `http://localhost:${port}/api/health`,
    timeout: 300_000,
    reuseExistingServer: !process.env.CI,
  },
  projects: [
    { name: 'chromium-desktop', use: { ...devices['Desktop Chrome'], ...desktop } },
    { name: 'chromium-phone', use: { ...devices['Pixel 7'], ...phone } },
    { name: 'firefox-desktop', use: { ...devices['Desktop Firefox'], ...desktop } },
    { name: 'webkit-phone', use: { ...devices['iPhone 13'], ...phone } },
  ],
});
