// LBL-01: QR codes, encoded in the browser. Medium error correction survives a scuffed label.
import qrcode from 'qrcode-generator';

export function qrMatrix(text: string): boolean[][] {
  const qr = qrcode(0, 'M');
  qr.addData(text);
  qr.make();
  const n = qr.getModuleCount();
  return Array.from({ length: n }, (_, r) => Array.from({ length: n }, (_, c) => qr.isDark(r, c)));
}

/** Dark modules as rectangles, one per horizontal run (fewer shapes in SVG and PDF). */
export function qrRuns(m: boolean[][]): { x: number; y: number; w: number }[] {
  const out: { x: number; y: number; w: number }[] = [];
  m.forEach((row, y) => {
    let start = -1;
    row.forEach((dark, x) => {
      if (dark && start < 0) start = x;
      if ((!dark || x === row.length - 1) && start >= 0) {
        out.push({ x: start, y, w: (dark ? x + 1 : x) - start });
        start = -1;
      }
    });
  });
  return out;
}
