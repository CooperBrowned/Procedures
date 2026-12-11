// LBL-02 PNG: the same drawing on a canvas at 300 dpi, pages stacked like the SVG.
import type { Page } from './layout';

const DPI = 300;
const PX = DPI / 25.4;

export async function toPng(ps: Page[]): Promise<Blob> {
  const gap = ps.length > 1 ? 4 : 0;
  const w = Math.max(...ps.map((p) => p.w));
  const h = ps.reduce((t, p) => t + p.h, 0) + gap * (ps.length - 1);
  const canvas = document.createElement('canvas');
  canvas.width = Math.ceil(w * PX);
  canvas.height = Math.ceil(h * PX);
  const ctx = canvas.getContext('2d')!;
  ctx.fillStyle = '#fff';
  ctx.fillRect(0, 0, canvas.width, canvas.height);
  ctx.fillStyle = '#000';
  ctx.textBaseline = 'alphabetic';
  let oy = 0;
  for (const p of ps) {
    for (const s of p.shapes) {
      if (s.t === 'rect') ctx.fillRect(s.x * PX, (s.y + oy) * PX, Math.ceil(s.w * PX), Math.ceil(s.h * PX));
      else {
        ctx.font = `${s.bold ? 'bold ' : ''}${s.size * PX}px ${s.mono ? '"Courier New", Courier, monospace' : 'Helvetica, Arial, sans-serif'}`;
        ctx.fillText(s.text, s.x * PX, (s.y + oy) * PX);
      }
    }
    oy += p.h + gap;
  }
  return new Promise((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('PNG export failed'))), 'image/png'));
}
