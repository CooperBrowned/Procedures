import AxeBuilder from '@axe-core/playwright';
import { writeFileSync } from 'node:fs';
import { expect, test, type Page } from '@playwright/test';

// LBL-06: print straight to a Nelko P21. The browser's serial port is replaced by a stand-in that
// records what the app writes and answers like the printer (one status byte per command).

async function api(page: Page, method: string, path: string, body?: unknown) {
  return page.evaluate(
    async ([method, path, body]) => {
      const r = await fetch(path as string, { method: method as string, headers: { 'Content-Type': 'application/json' }, body: body === undefined ? undefined : JSON.stringify(body) });
      return { status: r.status, body: await r.json().catch(() => null) };
    },
    [method, path, body] as const,
  );
}

type Fake = { writes: number[][]; opened: number; requested: number; granted: boolean; status: number; busyFor: number; silent: boolean; forgot: number };
const fake = (page: Page) => page.evaluate(() => (window as unknown as { __p21: Fake }).__p21);

test('lbl_06 a label prints on the P21 in one click once the printer is picked', async ({ page }) => {
  await page.addInitScript(() => {
    const state = { writes: [] as number[][], opened: 0, requested: 0, granted: false, status: 0, busyFor: 0, silent: false, forgot: 0 };
    (window as unknown as { __p21: typeof state }).__p21 = state;
    let ctl: ReadableStreamDefaultController<Uint8Array> | null = null;
    const port = {
      readable: null as ReadableStream<Uint8Array> | null,
      writable: null as WritableStream<Uint8Array> | null,
      async open() {
        state.opened++;
        port.readable = new ReadableStream({ start: (c) => void (ctl = c) });
        port.writable = new WritableStream({
          write(chunk) {
            state.writes.push(Array.from(chunk));
            // Like the P21: busy (0x20) while a label prints, if the test says so.
            const isQuery = chunk.length === 5 && chunk[0] === 0x1b;
            const b = isQuery && state.busyFor > 0 ? (state.busyFor--, 0x20) : state.status;
            if (!state.silent) setTimeout(() => ctl?.enqueue(new Uint8Array([b])), 30);
          },
        });
      },
      async close() {
        port.readable = null;
        port.writable = null;
      },
      async forget() {
        state.forgot++;
        state.granted = false;
      },
    };
    Object.defineProperty(navigator, 'serial', {
      configurable: true,
      value: {
        getPorts: async () => (state.granted ? [port] : []),
        requestPort: async () => {
          state.requested++;
          state.granted = true;
          return port;
        },
      },
    });
  });
  await page.goto('/');
  const email = `p21-${test.info().project.name}-${Date.now()}@example.test`;
  expect(await page.evaluate(async (email) => (await fetch('/auth/test-login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, name: 'Sam' }) })).status, email)).toBe(200);
  const ws = (await api(page, 'POST', '/api/workspaces', { name: 'Label bench' })).body.id as string;
  const inv = (p: string) => `/api/workspaces/${ws}/inv/${p}`;
  await api(page, 'PUT', inv('tree'), {
    level_widths: [1, 2],
    categories: [
      { id: 'e', parent_id: null, code: 'E', name: 'Electrical' },
      { id: 'e-pw', parent_id: 'e', code: 'PW', name: 'Power' },
    ],
  });
  const part = (await api(page, 'POST', inv('parts'), { kind: 'catalogue', name: 'Igniter harness assembly', category_id: 'e-pw', form: 'count', tracking: 'none' })).body;

  await page.goto(`/w/${ws}/parts/${part.part.id}`);
  await page.getByRole('button', { name: 'More actions' }).click();
  await page.getByRole('menuitem', { name: 'Label…' }).click();
  const dialog = page.getByRole('dialog');
  // The P21 is the default size.
  await expect(dialog.getByLabel('Label size')).toHaveValue('p21');
  await expect(dialog.getByRole('img', { name: /Preview/ })).toHaveAttribute('src', /^data:image\/png/);
  await expect(dialog.getByRole('button', { name: 'PDF' })).not.toHaveClass(/primary/);
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running'));
  const a11y = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa']).exclude('.toasts').analyze();
  expect(a11y.violations.map((v) => v.id)).toEqual([]);

  // First print: the browser asks which port once, then the label goes out.
  await dialog.getByRole('button', { name: 'Print on P21' }).click();
  await expect(dialog.getByRole('status')).toHaveText('Printed.');
  let f = await fake(page);
  expect(f.requested).toBe(1);
  expect(f.writes[0]).toEqual([0x1b, 0x21, 0x3f, 0x0d, 0x0a]);
  const job = f.writes[1]!;
  const text = String.fromCharCode(...job);
  expect(text.startsWith('\r\nSIZE 14 mm,40 mm\r\nGAP 5 mm,0 mm\r\nDIRECTION 1,1\r\nDENSITY 10\r\nCLS\r\nBITMAP 0,0,12,320,1,')).toBe(true);
  expect(text.endsWith('\r\nPRINT 1\r\n')).toBe(true);
  const dots = job.slice(text.indexOf(',1,') + 3, job.length - '\r\nPRINT 1\r\n'.length);
  expect(dots).toHaveLength(3840);
  // Something is drawn, and most of the label is white.
  const black = dots.reduce((n, b) => n + 8 - b.toString(2).replace(/0/g, '').length, 0);
  expect(black).toBeGreaterThan(400);
  expect(black).toBeLessThan(3840 * 8 * 0.5);
  if (process.env.P21_DUMP) writeFileSync(process.env.P21_DUMP, Buffer.from(job));

  // After the label, it asked again until the printer was done.
  expect(f.writes[2]).toEqual([0x1b, 0x21, 0x3f, 0x0d, 0x0a]);

  // Again: no question, same open port, darker; the printer is busy for a while and it waits.
  await page.evaluate(() => ((window as unknown as { __p21: Fake }).__p21.busyFor = 3));
  await dialog.getByLabel('Darkness').selectOption('14');
  await dialog.getByRole('button', { name: 'Print on P21' }).click();
  await expect(dialog.getByRole('status')).toHaveText('Printed.');
  f = await fake(page);
  expect(f.requested).toBe(1);
  expect(f.opened).toBe(1);
  expect(f.busyFor).toBe(0);
  expect(String.fromCharCode(...f.writes[f.writes.length - 2]!)).toContain('DENSITY 14\r\n');

  // Out of labels: says so, prints nothing.
  await page.evaluate(() => ((window as unknown as { __p21: Fake }).__p21.status = 4));
  const before = (await fake(page)).writes.length;
  await dialog.getByRole('button', { name: 'Print on P21' }).click();
  await expect(dialog.getByRole('alert')).toContainText('out of labels');
  expect((await fake(page)).writes.length).toBe(before + 1);

  // The wrong port (nothing answers): says so, forgets it, and asks which port next time.
  await page.evaluate(() => Object.assign((window as unknown as { __p21: Fake }).__p21, { status: 0, silent: true }));
  await dialog.getByRole('button', { name: 'Print on P21' }).click();
  await expect(dialog.getByRole('alert')).toContainText('didn’t answer');
  f = await fake(page);
  expect(f.forgot).toBe(1);
  await page.evaluate(() => ((window as unknown as { __p21: Fake }).__p21.silent = false));
  await dialog.getByRole('button', { name: 'Print on P21' }).click();
  await expect(dialog.getByRole('status')).toHaveText('Printed.');
  expect((await fake(page)).requested).toBe(2);
});
