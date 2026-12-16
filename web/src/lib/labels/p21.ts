// LBL-06: print straight to a Nelko P21 over Bluetooth serial (SPP), with Web Serial. The printer
// speaks a TSPL-like text protocol: a job is `SIZE`/`GAP`/`DENSITY`/`CLS`, then `BITMAP` with
// one bit per dot (1 = white, 0 = black), then `PRINT`. Protocol facts from the public
// reverse-engineering notes (github.com/merlinschumacher/nelko-p21-print), checked on a P21.
import { labelLines, type LabelData, type LineRole } from './layout';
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

/** Where the QR goes: 3 dots a module so every module is the same size, centered on the head. */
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
  /** Shrunk to fit, never cut. */
  keep: boolean;
  /** May run on to a second line when there's room. */
  wrap: boolean;
}

/** Dot sizes for each kind of line (`labelLines`): the IPN and code big, the rest small. */
const DOTS: Record<LineRole, number> = { key: 25, meta: 16, dims: 16, small: 14 };

/** LBL-02 on the P21: `labelLines` at the printer's sizes. Thin strokes fade on thermal paper, so
 * everything mono is bold. */
export function textLines(l: LabelData): TextLine[] {
  return labelLines(l).map((x) => ({ text: x.text, size: DOTS[x.role], bold: x.bold || x.mono, mono: x.mono, keep: x.keep, wrap: x.wrap }));
}

const MONO_FONT = 'Consolas, "Roboto Mono", "DejaVu Sans Mono", Menlo, "Courier New", monospace';
const SANS_FONT = 'Helvetica, Arial, sans-serif';
const GAP = 3;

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
  const font = (t: TextLine, size: number) => `${t.bold ? 'bold ' : ''}${size}px ${t.mono ? MONO_FONT : SANS_FONT}`;
  const width = (t: TextLine, size: number, s: string) => {
    ctx.font = font(t, size);
    return ctx.measureText(s).width;
  };
  // What's kept shrinks to fit the width (an IPN is read off a shelf: never cut it).
  const sized = lines.map((t) => {
    let size = t.size;
    if (t.keep) while (size > 11 && width(t, size, t.text) > area.w) size--;
    return { t, size };
  });
  // Lines are in priority order: leave off from the bottom what doesn't fit.
  const room = area.h - 4;
  const kept: typeof sized = [];
  let used = -GAP;
  for (const s of sized) {
    if (used + GAP + s.size > room) break;
    kept.push(s);
    used += GAP + s.size;
  }
  // A line that may wrap takes a second line when there's room for it.
  const placed: { t: TextLine; size: number; text: string }[] = [];
  for (const { t, size } of kept) {
    if (t.wrap && width(t, size, t.text) > area.w && used + GAP + size <= room) {
      let first = '';
      for (const w of t.text.split(/\s+/)) {
        const next = first ? `${first} ${w}` : w;
        if (width(t, size, next) > area.w) break;
        first = next;
      }
      if (first) {
        placed.push({ t, size, text: first }, { t, size, text: t.text.slice(first.length).trim() });
        used += GAP + size;
        continue;
      }
    }
    placed.push({ t, size, text: t.text });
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
    y += Math.round(p.size * 0.2) + GAP;
  }
  const px = ctx.getImageData(0, 0, LABEL_DOTS, HEAD_DOTS).data;
  return Array.from({ length: HEAD_DOTS }, (_, r) =>
    Array.from({ length: LABEL_DOTS }, (_, c) => {
      const i = (r * LABEL_DOTS + c) * 4;
      return px[i]! + px[i + 1]! + px[i + 2]! < 3 * 140;
    }),
  );
}

/**
 * A picture of the dots, for the dialog's preview (browser only). A thermal head's dots spread a
 * little into each other on the paper, so each is drawn as a round dot a bit bigger than its
 * square and the picture is shown smoothed, which is what a print looks like; drawing hard square
 * pixels and shrinking them to fit the dialog dropped whole rows and columns of dots.
 */
export function dotsPreview(dots: Dots, scale = 4): string {
  const canvas = document.createElement('canvas');
  canvas.width = LABEL_DOTS * scale;
  canvas.height = HEAD_DOTS * scale;
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = '#1a1a1a';
  const r = scale * 0.68;
  ctx.beginPath();
  dots.forEach((row, y) =>
    row.forEach((on, x) => {
      if (!on) return;
      const cx = (x + 0.5) * scale;
      const cy = (y + 0.5) * scale;
      ctx.moveTo(cx + r, cy);
      ctx.arc(cx, cy, r, 0, Math.PI * 2);
    }),
  );
  ctx.fill();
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
