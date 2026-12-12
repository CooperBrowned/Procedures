import { expect, test, type Page } from '@playwright/test';

// Putting pictures into a step the ways people try first (docs/ui-flows/procedures/add-images-to-
// a-step.md): several at once from the picker, a paste, a drop. Then the full-screen viewer: it
// fills the screen, zooms keeping its shape, and closes on a click outside the picture.

async function jpeg(page: Page, w: number, h: number): Promise<number[]> {
  return page.evaluate(
    async ([w, h]) => {
      const c = document.createElement('canvas');
      c.width = w;
      c.height = h;
      const g = c.getContext('2d')!;
      const grad = g.createLinearGradient(0, 0, w, h);
      grad.addColorStop(0, '#0a4');
      grad.addColorStop(1, '#04a');
      g.fillStyle = grad;
      g.fillRect(0, 0, w, h);
      const blob: Blob = await new Promise((r) => c.toBlob((b) => r(b!), 'image/jpeg', 0.9));
      return Array.from(new Uint8Array(await blob.arrayBuffer()));
    },
    [w, h] as const,
  );
}

// Paste or drop a picture the way the browser delivers one from the clipboard or the desktop.
async function deliver(page: Page, selector: string, kind: 'paste' | 'drop', bytes: number[]) {
  await page.evaluate(
    ([selector, kind, bytes]) => {
      const el = document.querySelector(selector as string)!;
      const dt = new DataTransfer();
      dt.items.add(new File([new Uint8Array(bytes as number[])], 'image.jpg', { type: 'image/jpeg' }));
      if (kind === 'paste') el.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
      else {
        el.dispatchEvent(new DragEvent('dragover', { dataTransfer: dt, bubbles: true, cancelable: true }));
        el.dispatchEvent(new DragEvent('drop', { dataTransfer: dt, bubbles: true, cancelable: true }));
      }
    },
    [selector, kind, bytes] as const,
  );
}

test('img_01 pictures go in by picker, paste and drop, and open full screen', async ({ page, browserName }) => {
  // Pastes are simulated: Firefox ignores a made-up paste carrying a file, and WebKit's driver
  // can't grant clipboard access. Like the offline test, they run in Chromium only.
  const pastes = browserName === 'chromium';
  await page.goto('/');
  const email = `img-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Pat' }) })).status, email)).toBe(200);
  const proc = await page.evaluate(async () => (await (await fetch('/api/procedures', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title: 'Mount the motor' }) })).json()).id as string);

  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: '+ Add step' }).click();
  await page.getByLabel('Step 1 title').fill('Fit the bracket');
  const thumbs = page.locator('.images-strip .thumb');
  await expect(page.getByText('or paste or drop pictures anywhere in this step')).toBeVisible();

  // Several files from the picker at once.
  const square = Buffer.from(await jpeg(page, 1600, 1600));
  await page.getByLabel('Add images to step 1').setInputFiles([
    { name: 'bracket.jpg', mimeType: 'image/jpeg', buffer: square },
    { name: 'bolts.jpg', mimeType: 'image/jpeg', buffer: Buffer.from(await jpeg(page, 800, 600)) },
  ]);
  await expect(thumbs).toHaveCount(2);

  let count = 2;

  // A pasted screenshot goes in at the cursor, named after the step.
  const text = page.getByLabel('Step 1 instructions');
  await text.fill('Line one\nLine two');
  if (pastes) {
    await text.evaluate((t: HTMLTextAreaElement) => t.setSelectionRange(8, 8));
    await deliver(page, 'textarea[aria-label="Step 1 instructions"]', 'paste', await jpeg(page, 640, 480));
    await expect(thumbs).toHaveCount(++count);
    await expect(text).toHaveValue(/^Line one\n!\[Fit the bracket\]\([^)]+\)\n\nLine two/);
  }

  // A picture dropped onto the step.
  await deliver(page, '.node-body', 'drop', await jpeg(page, 700, 500));
  await expect(thumbs).toHaveCount(++count);
  // The same picture again is one attachment, not a second thumbnail.
  await deliver(page, '.node-body', 'drop', await jpeg(page, 700, 500));
  const placed = new RegExp(`(!\\[Fit the bracket\\]\\([^)]+\\)[\\s\\S]*){${pastes ? 3 : 2}}`);
  await expect(text).toHaveValue(placed);
  await expect(thumbs).toHaveCount(count);
  await expect(page.getByText('All changes saved')).toBeVisible();

  // Full screen: open the square picture from the preview.
  await page.getByRole('button', { name: 'Preview', exact: true }).first().click();
  await page.locator('.step-preview').getByRole('button', { name: 'Open image bracket' }).click();
  const viewer = page.getByRole('dialog', { name: 'bracket' });
  await expect(viewer).toBeVisible();
  const img = viewer.locator('img');
  const stage = await viewer.locator('.lightbox-stage').boundingBox();
  await expect.poll(async () => (await img.boundingBox())!.width).toBeGreaterThan(Math.min(stage!.width, stage!.height) * 0.95);
  const fitted = (await img.boundingBox())!;
  expect(Math.abs(fitted.width - fitted.height)).toBeLessThan(2);

  // A click zooms in, keeping the shape; another zooms back out.
  await viewer.getByRole('button', { name: 'Zoom in' }).click();
  await expect(viewer.getByRole('button', { name: 'Zoom out' })).toBeVisible();
  const zoomed = (await img.boundingBox())!;
  expect(zoomed.width).toBeGreaterThan(fitted.width * 1.5);
  expect(Math.abs(zoomed.width - zoomed.height)).toBeLessThan(2);
  await viewer.getByRole('button', { name: 'Zoom out' }).click();
  await expect(viewer.getByRole('button', { name: 'Zoom in' })).toBeVisible();

  // A click outside the picture closes it.
  await page.mouse.click(stage!.x + 4, stage!.y + stage!.height - 4);
  await expect(viewer).toBeHidden();

  if (!pastes) return;

  // The editor's Paste button with a screenshot copied puts it into the step being edited.
  await page.getByRole('button', { name: 'Write', exact: true }).first().click();
  await page.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: new URL(page.url()).origin });
  await page.evaluate(async () => {
    const c = document.createElement('canvas');
    c.width = 300;
    c.height = 200;
    c.getContext('2d')!.fillRect(0, 0, 120, 80);
    const png: Blob = await new Promise((r) => c.toBlob((b) => r(b!), 'image/png'));
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': png })]);
  });
  if (test.info().project.name.includes('phone')) {
    await page.getByRole('button', { name: 'Paste', exact: true }).click();
    await expect(page.getByText('Added the picture to step 1')).toBeVisible();
    await expect(thumbs).toHaveCount(++count);
  }
  // Ctrl+V with nothing focused does the same.
  await page.locator('body').click({ position: { x: 2, y: 200 } });
  await deliver(page, 'body', 'paste', await jpeg(page, 333, 222));
  await expect(page.getByText(/Added the picture to step 1/).last()).toBeVisible();
  await expect(thumbs).toHaveCount(++count);
});

test('md_01 formatting shortcuts and buttons in the instructions', async ({ page }) => {
  await page.goto('/');
  const email = `md-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Pat' }) })).status, email)).toBe(200);
  const proc = await page.evaluate(async () => (await (await fetch('/api/procedures', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ title: 'Format me' }) })).json()).id as string);
  await page.goto(`/p/${proc}/rev/A`);
  await expect(page.getByText('All changes saved')).toBeVisible();
  await page.getByRole('button', { name: '+ Add step' }).click();
  const text = page.getByLabel('Step 1 instructions');

  // Ctrl+B on a selected word.
  await text.fill('Torque the bolts');
  await text.evaluate((t: HTMLTextAreaElement) => t.setSelectionRange(11, 16));
  await text.press('Control+b');
  await expect(text).toHaveValue('Torque the **bolts**');
  // Again unbolds.
  await text.press('Control+b');
  await expect(text).toHaveValue('Torque the bolts');

  // The toolbar's Italic, for phones and anyone who doesn't know the shortcut.
  await text.evaluate((t: HTMLTextAreaElement) => t.setSelectionRange(0, 6));
  await page.getByRole('toolbar', { name: 'Formatting for step 1' }).getByRole('button', { name: /^Italic/ }).click();
  await expect(text).toHaveValue('*Torque* the bolts');

  // Lists continue on Enter and end on an empty item.
  await text.fill('');
  await text.press('Control+Shift+8');
  await text.pressSequentially('Washer');
  await text.press('Enter');
  await text.pressSequentially('Nut');
  await text.press('Enter');
  await text.press('Enter');
  await text.pressSequentially('Done');
  await expect(text).toHaveValue('- Washer\n- Nut\nDone');
  await expect(page.getByText('All changes saved')).toBeVisible();
});
