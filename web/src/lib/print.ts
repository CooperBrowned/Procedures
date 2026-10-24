// Export a revision as a printable checklist (PDF): the browser's own print, so "Save as PDF" (or
// a printer) gives sharp text and real page breaks, with no PDF library. The checklist is drawn
// into this page, hidden on screen, and print styles (app.css, .print-root) show only it.

import { flushSync, mount, unmount } from 'svelte';
import PrintChecklist from './components/PrintChecklist.svelte';
import type { RevisionContent } from './editor/content';

export interface ChecklistSource {
  title: string;
  description: string;
  letter: string;
  content: RevisionContent;
  lockedMs: number | null;
  hash: string | null;
}

let cleanup: (() => void) | null = null;

export async function printChecklist(source: ChecklistSource) {
  cleanup?.();
  const host = document.createElement('div');
  host.className = 'print-root';
  document.body.append(host);
  const sheet = mount(PrintChecklist, { target: host, props: source });
  flushSync();

  // Images are lazy elsewhere, and the sheet is hidden on screen: fetch them now so they print.
  const images = Array.from(host.querySelectorAll('img'));
  for (const img of images) img.loading = 'eager';
  await Promise.race([Promise.all(images.map((i) => i.decode().catch(() => {}))), new Promise((r) => setTimeout(r, 10_000))]);

  // The suggested PDF file name comes from the page title.
  const title = document.title;
  document.title = `${source.title} - Rev ${source.letter} checklist`;
  document.documentElement.classList.add('printing');

  cleanup = () => {
    cleanup = null;
    removeEventListener('afterprint', done);
    document.documentElement.classList.remove('printing');
    document.title = title;
    unmount(sheet);
    host.remove();
  };
  const done = () => cleanup?.();
  // Desktop browsers block in print() until the dialog closes; phones return at once and fire
  // afterprint later. Either way the sheet goes once printing is over.
  addEventListener('afterprint', done);
  window.print();
}
