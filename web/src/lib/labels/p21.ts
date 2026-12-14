// LBL-06: print straight to a Nelko P21 over Bluetooth serial (SPP), with Web Serial. The printer
// speaks a TSPL-like text protocol: a job is `SIZE`/`GAP`/`DENSITY`/`CLS`, then `BITMAP` with
// one bit per dot (1 = white, 0 = black), then `PRINT`. Protocol facts from the public
// reverse-engineering notes (github.com/merlinschumacher/nelko-p21-print), checked on a P21.
import type { LabelData } from './layout';
import { qrMatrix } from './qr';

/** The head is 96 dots (12 mm at 203 dpi) across the 14 mm tape; a 40 mm label is 320 dots. */
export const HEAD_DOTS = 96;
export const LABEL_DOTS = 320;
const ROW_BYTES = HEAD_DOTS / 8;

/** Darkness the printer accepts (DENSITY). */
export const DENSITY_MIN = 1;
export const DENSITY_MAX = 15;
export const DENSITY_DEFAULT = 10;

// ---- Drawing --------------------------------------------------------------------------------

/** A label as people read it: `LABEL_DOTS` wide, `HEAD_DOTS` tall, true = black. */
export type Dots = boolean[][];

/** Where the QR goes: 3 dots a module so every module is the same size, centred on the head. */
export function qrPlacement(modules: number): { cell: number; x: number; y: number; side: number } {
  const cell = Math.max(1, Math.floor(HEAD_DOTS / modules));
  const side = cell * modules;
  const y = Math.floor((HEAD_DOTS - side) / 2);
  // The 1 mm of tape beyond the head on each side is quiet zone above and below; leave at least
  // 2 modules on the left too.
  return { cell, x: Math.max(y, cell * 2), y, side };
}

/**
 * The label on the printer's dot grid: the QR drawn module by module, then the text drawn by
 * `drawText` (a canvas in the browser) into the area to its right and thresholded.
 */
export function labelDots(l: LabelData, text: (area: { x: number; w: number; h: number }, lines: TextLine[]) => Dots): Dots {
  const m = qrMatrix(l.url);
  const q = qrPlacement(m.length);
  const tx = q.x + q.side + q.cell * 2;
  const area = { x: tx, w: LABEL_DOTS - tx - 4, h: HEAD_DOTS };
  const dots = text(area, textLines(l));
  m.forEach((row, r) =>
    row.forEach((dark, c) => {
      if (!dark) return;
      for (let dy = 0; dy < q.cell; dy++) for (let dx = 0; dx < q.cell; dx++) dots[q.y + r * q.cell + dy]![q.x + c * q.cell + dx] = true;
    }),
  );
  return dots;
}

export interface TextLine {
  text: string;
  /** Font size in dots. */
  size: number;
  bold: boolean;
  mono: boolean;
}

/** What the text area says, by priority: the IPN (which carries the revision) and the serial or
 * lot, each on its own line since both are needed to look it up; then the nice-to-haves (category,
 * then name) on one smaller line, cut or wrapped as room allows. A location: its name, then path. */
export function textLines(l: LabelData): TextLine[] {
  const out: TextLine[] = [];
  if (l.ipn) out.push({ text: l.ipn, size: 24, bold: true, mono: true });
  else out.push({ text: l.name, size: 22, bold: true, mono: false });
  if (l.code) out.push({ text: l.code, size: 21, bold: true, mono: true });
  const rest = [l.extra ?? '', l.ipn ? l.name : ''].filter(Boolean).join(' · ');
  if (rest) out.push({ text: rest, size: 16, bold: false, mono: false });
  return out;
}

/** Draw `lines` on a canvas the size of the label and threshold it (browser only). */
export function canvasText(area: { x: number; w: number; h: number }, lines: TextLine[]): Dots {
  const canvas = document.createElement('canvas');
  canvas.width = LABEL_DOTS;
  canvas.height = HEAD_DOTS;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, LABEL_DOTS, HEAD_DOTS);
  ctx.fillStyle = '#000';
  ctx.textBaseline = 'alphabetic';
  const font = (t: TextLine, size: number) => `${t.bold ? 'bold ' : ''}${size}px ${t.mono ? '"Courier New", Courier, monospace' : 'Helvetica, Arial, sans-serif'}`;
  // The first line shrinks to fit (an IPN is read off a shelf, so never cut it); the rest are
  // cut with an ellipsis, and the last line wraps once if there's room.
  const placed: { t: TextLine; size: number; text: string }[] = [];
  lines.forEach((t, i) => {
    let size = t.size;
    ctx.font = font(t, size);
    if (i === 0) {
      while (size > 12 && ctx.measureText(t.text).width > area.w) ctx.font = font(t, --size);
    }
    placed.push({ t, size, text: t.text });
  });
  const gap = 3;
  let used = placed.reduce((h, p) => h + p.size + gap, -gap);
  const last = placed[placed.length - 1];
  if (last && placed.length > 1) {
    ctx.font = font(last.t, last.size);
    if (ctx.measureText(last.text).width > area.w && used + last.size + gap <= area.h - 4) {
      const words = last.text.split(/\s+/);
      let first = '';
      for (const w of words) {
        const next = first ? `${first} ${w}` : w;
        if (ctx.measureText(next).width > area.w) break;
        first = next;
      }
      if (first && first !== last.text) {
        placed.push({ t: last.t, size: last.size, text: last.text.slice(first.length).trim() });
        last.text = first;
        used += last.size + gap;
      }
    }
  }
  let y = Math.max(2, Math.floor((area.h - used) / 2));
  for (const p of placed) {
    ctx.font = font(p.t, p.size);
    let s = p.text;
    if (ctx.measureText(s).width > area.w) {
      while (s.length > 1 && ctx.measureText(`${s}…`).width > area.w) s = s.slice(0, -1);
      s = `${s.trimEnd()}…`;
    }
    y += Math.round(p.size * 0.8);
    ctx.fillText(s, area.x, y);
    y += Math.round(p.size * 0.2) + gap;
  }
  const px = ctx.getImageData(0, 0, LABEL_DOTS, HEAD_DOTS).data;
  return Array.from({ length: HEAD_DOTS }, (_, r) =>
    Array.from({ length: LABEL_DOTS }, (_, c) => {
      const i = (r * LABEL_DOTS + c) * 4;
      return px[i]! + px[i + 1]! + px[i + 2]! < 3 * 140;
    }),
  );
}

/** A picture of the dots, for the dialog's preview (browser only). */
export function dotsPreview(dots: Dots, scale = 3): string {
  const canvas = document.createElement('canvas');
  canvas.width = LABEL_DOTS * scale;
  canvas.height = HEAD_DOTS * scale;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = '#000';
  dots.forEach((row, r) => row.forEach((on, c) => on && ctx.fillRect(c * scale, r * scale, scale, scale)));
  return canvas.toDataURL('image/png');
}

// ---- The print job --------------------------------------------------------------------------

/**
 * The head prints `HEAD_DOTS` across the tape and the label runs along it, so the picture is
 * turned a quarter clockwise; then packed 8 dots a byte, first dot in the high bit, 1 = white.
 */
export function headBitmap(dots: Dots): Uint8Array {
  const out = new Uint8Array(ROW_BYTES * LABEL_DOTS).fill(0xff);
  for (let y = 0; y < LABEL_DOTS; y++) {
    for (let x = 0; x < HEAD_DOTS; x++) {
      // Quarter turn clockwise: head dot (x, y) is label dot (column y, row HEAD_DOTS-1-x).
      if (dots[HEAD_DOTS - 1 - x]?.[y]) out[y * ROW_BYTES + (x >> 3)]! &= ~(0x80 >> (x & 7));
    }
  }
  return out;
}

const ascii = (s: string) => new TextEncoder().encode(s);

/** One label's job: settings, the bitmap, then PRINT. */
export function printJob(bitmap: Uint8Array, density = DENSITY_DEFAULT, copies = 1): Uint8Array {
  const d = Math.min(DENSITY_MAX, Math.max(DENSITY_MIN, Math.round(density)));
  const head = ascii(`\r\nSIZE 14 mm,40 mm\r\nGAP 5 mm,0 mm\r\nDIRECTION 1,1\r\nDENSITY ${d}\r\nCLS\r\nBITMAP 0,0,${ROW_BYTES},${LABEL_DOTS},1,`);
  const tail = ascii(`\r\nPRINT ${Math.max(1, Math.round(copies))}\r\n`);
  const job = new Uint8Array(head.length + bitmap.length + tail.length);
  job.set(head, 0);
  job.set(bitmap, head.length);
  job.set(tail, head.length + bitmap.length);
  return job;
}

/** `ESC ! ?`: the printer answers one status byte. */
export const STATUS_QUERY = new Uint8Array([0x1b, 0x21, 0x3f, 0x0d, 0x0a]);

/** Status while a label prints (about 4 s on a P21, measured), then 0. */
export const BUSY = 0x20;

/** What a non-zero status byte means, in words. */
export function statusProblem(b: number): string | null {
  if (b === 0) return null;
  if (b === BUSY) return 'The printer is still busy. Wait for it to finish, then try again.';
  if (b & 0x01) return 'The printer’s lid is open. Close it and try again.';
  if (b & 0x04) return 'The printer is out of labels. Load a roll and try again.';
  return `The printer isn’t ready (status ${b}). Check the labels and lid, then try again.`;
}

// ---- Web Serial -----------------------------------------------------------------------------

/** Serial Port Profile: how a Bluetooth printer appears as a serial port. */
const SPP = '00001101-0000-1000-8000-00805f9b34fb';

/* Minimal Web Serial types (not in TypeScript's DOM library yet). */
interface SerialPortLike {
  open(o: { baudRate: number }): Promise<void>;
  close(): Promise<void>;
  /** Drop the browser's permission for this port (Chrome 103+). */
  forget?(): Promise<void>;
  readable: ReadableStream<Uint8Array> | null;
  writable: WritableStream<Uint8Array> | null;
}
interface SerialLike {
  getPorts(): Promise<SerialPortLike[]>;
  requestPort(o?: { allowedBluetoothServiceClassIds?: string[] }): Promise<SerialPortLike>;
}
const serial = (): SerialLike | undefined => (navigator as Navigator & { serial?: SerialLike }).serial;

/** Whether this browser can talk to a serial printer (Chrome or Edge on a computer or Android). */
export const canPrintP21 = () => typeof navigator !== 'undefined' && !!serial();

let open: { port: SerialPortLike; reader: ReadableStreamDefaultReader<Uint8Array>; idle: ReturnType<typeof setTimeout> | null } | null = null;
let replies: number[] = [];
const IDLE_CLOSE_MS = 60_000;

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function pump(reader: ReadableStreamDefaultReader<Uint8Array>) {
  try {
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      if (value) replies.push(...value);
    }
  } catch {
    // closed or disconnected
  }
}

async function closePort() {
  const o = open;
  open = null;
  if (!o) return;
  if (o.idle) clearTimeout(o.idle);
  try {
    await o.reader.cancel();
  } catch {
    /* already gone */
  }
  o.reader.releaseLock();
  try {
    await o.port.close();
  } catch {
    /* already gone */
  }
}

/**
 * The printer's port, opened. The first time, the browser asks which port (it remembers the
 * answer); `choose` asks again. The port stays open for a minute after the last label so the
 * next one prints straight away, then closes and the printer's Bluetooth link drops.
 */
async function connect(choose: boolean): Promise<NonNullable<typeof open>> {
  const s = serial();
  if (!s) throw new Error('This browser can’t reach a Bluetooth printer. Use Chrome or Edge on a computer or Android phone.');
  if (open && !choose) return open;
  await closePort();
  const known = choose ? [] : await s.getPorts();
  const port = known.length === 1 ? known[0]! : await s.requestPort({ allowedBluetoothServiceClassIds: [SPP] });
  try {
    await port.open({ baudRate: 115200 });
  } catch (e) {
    const msg = e instanceof Error ? e.message : String(e);
    throw new Error(`Couldn’t connect to the printer. Check it’s on and paired, and that no other app is using it. (${msg})`);
  }
  if (!port.readable) throw new Error('The printer’s port opened without a way to read from it.');
  const reader = port.readable.getReader();
  open = { port, reader, idle: null };
  replies = [];
  void pump(reader);
  await sleep(600); // the Bluetooth link settles after it opens
  return open;
}

async function write(o: NonNullable<typeof open>, bytes: Uint8Array) {
  if (!o.port.writable) throw new Error('The printer’s port can’t be written to.');
  const w = o.port.writable.getWriter();
  try {
    await w.write(bytes);
  } finally {
    w.releaseLock();
  }
}

/** Wait for `n` reply bytes, up to `ms`; returns what arrived. */
async function reply(n: number, ms: number): Promise<number[]> {
  const end = Date.now() + ms;
  while (replies.length < n && Date.now() < end) await sleep(25);
  return replies.splice(0, Math.max(n, replies.length));
}

/**
 * Ask for the status until the printer isn't busy, up to `ms`. Returns the status, or null if
 * nothing answered (a busy P21 still answers, with `BUSY`).
 */
async function settled(o: NonNullable<typeof open>, ms: number): Promise<number | null> {
  const end = Date.now() + ms;
  let last: number | null = null;
  do {
    replies = [];
    await write(o, STATUS_QUERY);
    const r = await reply(1, 1500);
    last = r.length ? r[r.length - 1]! : null;
    if (last !== BUSY) return last;
    await sleep(300);
  } while (Date.now() < end);
  return last;
}

/**
 * Print each bitmap as its own label. `choose` asks which port to use (to switch printers).
 * Calls `progress(done, total)` after each label.
 */
export async function printP21(bitmaps: Uint8Array[], opts: { density?: number; choose?: boolean; progress?: (done: number, total: number) => void } = {}) {
  let o = await connect(!!opts.choose);
  if (o.idle) clearTimeout(o.idle);
  try {
    for (let i = 0; i < bitmaps.length; i++) {
      let st: number | null;
      try {
        st = await settled(o, 15_000);
      } catch {
        // The link dropped since the last label (the printer slept): connect again once.
        await closePort();
        o = await connect(false);
        st = await settled(o, 15_000);
      }
      if (st === null) {
        // Not the printer (on Windows, Bluetooth's incoming port has the same name), or it's off.
        const port = o.port;
        await closePort();
        await port.forget?.().catch(() => undefined);
        throw new Error('The printer didn’t answer. Check it’s on and paired, then print again and pick the P21’s port (if there are two Bluetooth serial ports, try the other one).');
      }
      const problem = statusProblem(st);
      if (problem) throw new Error(problem);
      await write(o, printJob(bitmaps[i]!, opts.density));
      // It acknowledges the job at once, then reports busy until the label is out.
      await sleep(500);
      const after = await settled(o, 20_000);
      const late = after === null ? null : statusProblem(after);
      if (late) throw new Error(late);
      opts.progress?.(i + 1, bitmaps.length);
    }
  } catch (e) {
    await closePort();
    throw e;
  }
  o.idle = setTimeout(() => void closePort(), IDLE_CLOSE_MS);
}
