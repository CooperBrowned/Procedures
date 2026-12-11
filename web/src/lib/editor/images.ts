// Pictures into a step (EDIT-07, IMG-02): from the + Image picker (several at once), a paste or a
// drop on the step, or the editor's Paste button. Each is compressed, uploaded, attached to the step
// and referenced from its Markdown: at `at` (a caret position) when given, otherwise at the end.

import type * as Y from 'yjs';
import { uploadImage } from '../images/upload';
import { imageUrl } from '../markdown';
import { feedback } from '../ui/feedback.svelte';
import { addImage, nodesOf } from './doc';

export const imageFiles = (list: FileList | File[] | null | undefined) => Array.from(list ?? []).filter((f) => f.type.startsWith('image/'));

const KEEP = 'procedures.keepFullRes';
/** IMG-02: Keep full resolution, remembered on this device for the next pictures. */
export const keepFullRes = {
  get: () => localStorage.getItem(KEEP) === '1',
  set: (v: boolean) => localStorage.setItem(KEEP, v ? '1' : '0'),
};

/** Returns how many were added; stops at the first failure (with its message shown). */
export async function insertImages(opts: {
  doc: Y.Doc;
  nodeId: string;
  procedureId: string;
  files: File[];
  at?: number | null;
  /** Name for a picture that has none of its own (a pasted screenshot is called "image"). */
  fallbackAlt: string;
  onprogress?: (done: number) => void;
}): Promise<number> {
  const { doc, nodeId, procedureId, files, fallbackAlt } = opts;
  const instructions = nodesOf(doc).get(nodeId)?.get('instructions') as Y.Text | undefined;
  if (!instructions) return 0;
  let pos = opts.at ?? null;
  let added = 0;
  for (const [k, file] of files.entries()) {
    const ok = await feedback.attempt(async () => {
      const { attachment } = await uploadImage(procedureId, file, keepFullRes.get());
      const base = file.name.replace(/\.[^.]+$/, '');
      const alt = !base || /^image$/i.test(base) ? `${fallbackAlt}${files.length > 1 ? ` (${k + 1})` : ''}` : base;
      addImage(doc, nodeId, { sha256: attachment.sha256, alt });
      doc.transact(() => {
        const md = `![${alt}](${imageUrl(attachment.sha256)})`;
        if (pos === null) {
          const sep = instructions.length && !instructions.toString().endsWith('\n') ? '\n\n' : '';
          instructions.insert(instructions.length, `${sep}${md}\n`);
        } else {
          const text = instructions.toString();
          const line = `${pos > 0 && text[pos - 1] !== '\n' ? '\n' : ''}${md}\n`;
          instructions.insert(pos, line);
          pos += line.length;
        }
      });
      return true; // attempt() gives back undefined on failure
    });
    if (!ok) break;
    added++;
    opts.onprogress?.(added);
  }
  return added;
}
