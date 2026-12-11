// LBL-02: a small PDF writer for labels: filled rectangles (the QR code) and text in the
// standard fonts every PDF reader has, at true size. Text is WinAnsi; anything else prints '?'.
import type { Page } from './layout';

const PT = 72 / 25.4;
const n = (v: number) => (Math.round(v * 1000) / 1000).toString();

const WIN_ANSI: Record<string, number> = { '€': 0x80, '‚': 0x82, '„': 0x84, '…': 0x85, '‘': 0x91, '’': 0x92, '“': 0x93, '”': 0x94, '•': 0x95, '–': 0x96, '—': 0x97, '™': 0x99 };

function hex(text: string): string {
  let out = '';
  for (const ch of text) {
    const c = ch.codePointAt(0)!;
    const b = WIN_ANSI[ch] ?? ((c >= 0x20 && c <= 0x7e) || (c >= 0xa0 && c <= 0xff) ? c : 0x3f);
    out += b.toString(16).padStart(2, '0');
  }
  return `<${out}>`;
}

function content(p: Page): string {
  const ops: string[] = ['0 g'];
  for (const s of p.shapes) {
    if (s.t === 'rect') ops.push(`${n(s.x * PT)} ${n((p.h - s.y - s.h) * PT)} ${n(s.w * PT)} ${n(s.h * PT)} re f`);
  }
  for (const s of p.shapes) {
    if (s.t !== 'text') continue;
    const font = s.mono ? (s.bold ? '/F4' : '/F3') : s.bold ? '/F2' : '/F1';
    ops.push(`BT ${font} ${n(s.size * PT)} Tf ${n(s.x * PT)} ${n((p.h - s.y) * PT)} Td ${hex(s.text)} Tj ET`);
  }
  return ops.join('\n');
}

/** Pages to a PDF file. Everything written is ASCII, so string offsets are byte offsets. */
export function toPdf(pages: Page[]): Uint8Array {
  const objs: string[] = [];
  const fonts = ['Helvetica', 'Helvetica-Bold', 'Courier', 'Courier-Bold'];
  // 1 catalog, 2 pages, 3–6 fonts, then a page and its content per page.
  const first = 7;
  const kids = pages.map((_, i) => `${first + i * 2} 0 R`).join(' ');
  objs.push('<< /Type /Catalog /Pages 2 0 R >>');
  objs.push(`<< /Type /Pages /Kids [${kids}] /Count ${pages.length} >>`);
  for (const f of fonts) objs.push(`<< /Type /Font /Subtype /Type1 /BaseFont /${f} /Encoding /WinAnsiEncoding >>`);
  pages.forEach((p, i) => {
    const c = content(p);
    objs.push(
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${n(p.w * PT)} ${n(p.h * PT)}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >> >> /Contents ${first + i * 2 + 1} 0 R >>`,
    );
    objs.push(`<< /Length ${c.length} >>\nstream\n${c}\nendstream`);
  });
  let out = '%PDF-1.4\n';
  const offsets: number[] = [];
  objs.forEach((o, i) => {
    offsets.push(out.length);
    out += `${i + 1} 0 obj\n${o}\nendobj\n`;
  });
  const xref = out.length;
  out += `xref\n0 ${objs.length + 1}\n0000000000 65535 f \n`;
  for (const o of offsets) out += `${String(o).padStart(10, '0')} 00000 n \n`;
  out += `trailer\n<< /Size ${objs.length + 1} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return new TextEncoder().encode(out);
}
