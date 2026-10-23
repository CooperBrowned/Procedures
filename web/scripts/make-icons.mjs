// Renders the app icons from the logo (web/public/icons/icon.svg) with headless Chromium.
// Run from the repo root after changing the logo: node web/scripts/make-icons.mjs
import { chromium } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const dir = join(import.meta.dirname, '..', 'public', 'icons');
// Solid dark logo for icons on a white tile (the SVG's dark-mode rule doesn't apply here).
const svg = readFileSync(join(dir, 'icon.svg'), 'utf8').replace(/<style>[\s\S]*?<\/style>/, '').replace('<g ', '<g fill="#111" ');

// [file, size, logo scale within the tile, rounded corners?]
const icons = [
  ['icon-192.png', 192, 0.82, false],
  ['icon-512.png', 512, 0.82, false],
  // Android masks icons to a circle or squircle: keep the logo inside the central 80% safe zone.
  ['maskable-512.png', 512, 0.62, false],
  // iOS adds its own rounded corners and doesn't allow transparency.
  ['apple-touch-icon.png', 180, 0.78, false],
  ['favicon-32.png', 32, 1.0, false],
  // Google OAuth consent screen: 120x120, JPG/PNG/BMP, under 1 MB.
  ['google-consent-120.png', 120, 0.86, false],
];

const browser = await chromium.launch();
const page = await browser.newPage({ deviceScaleFactor: 1 });
for (const [file, size, scale] of icons) {
  const inner = Math.round(size * scale);
  await page.setViewportSize({ width: size, height: size });
  await page.setContent(
    `<html><body style="margin:0;width:${size}px;height:${size}px;display:grid;place-items:center;background:#fff">
       <div style="width:${inner}px;height:${inner}px">${svg.replace(/width="512" height="512"/, `width="${inner}" height="${inner}"`)}</div>
     </body></html>`,
  );
  await page.screenshot({ path: join(dir, file), omitBackground: false });
  console.log(`${file} ${size}x${size}`);
}
await browser.close();
