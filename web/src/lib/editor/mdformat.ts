// Markdown formatting for a plain textarea: the shortcuts people expect from any editor (Ctrl+B
// bold, Ctrl+I italic, Ctrl+K link, Ctrl+E code, Ctrl+Shift+7/8 lists) and list continuation on
// Enter. Pure functions over (text, selection) so they're testable; the field applies the result.

export type MdFormat = 'bold' | 'italic' | 'code' | 'link' | 'bullets' | 'numbers';

export interface Edit {
  text: string;
  start: number;
  end: number;
}

function wrap(text: string, s: number, e: number, mark: string, placeholder: string): Edit {
  const sel = text.slice(s, e);
  // Already wrapped (markers just outside or inside the selection): unwrap.
  if (text.slice(s - mark.length, s) === mark && text.slice(e, e + mark.length) === mark && !(mark === '*' && text.slice(s - 2, s) === '**' && text.slice(e, e + 2) === '**' && text.slice(s - 3, s) !== '***')) {
    return { text: text.slice(0, s - mark.length) + sel + text.slice(e + mark.length), start: s - mark.length, end: e - mark.length };
  }
  if (sel.length >= mark.length * 2 && sel.startsWith(mark) && sel.endsWith(mark)) {
    const inner = sel.slice(mark.length, sel.length - mark.length);
    return { text: text.slice(0, s) + inner + text.slice(e), start: s, end: s + inner.length };
  }
  // Keep surrounding spaces outside the markers ("**word** " not "**word **").
  const lead = sel.length - sel.trimStart().length;
  const trail = sel.length - sel.trimEnd().length;
  const core = sel.trim() || placeholder;
  const out = `${sel.slice(0, lead)}${mark}${core}${mark}${sel.slice(sel.length - trail)}`;
  const start = s + lead + mark.length;
  return { text: text.slice(0, s) + out + text.slice(e), start, end: start + core.length };
}

function lines(text: string, s: number, e: number, kind: 'bullets' | 'numbers'): Edit {
  const from = text.lastIndexOf('\n', s - 1) + 1;
  let to = text.indexOf('\n', e > s && text[e - 1] === '\n' ? e - 1 : e);
  if (to < 0) to = text.length;
  const block = text.slice(from, to).split('\n');
  const isBullet = (l: string) => /^\s*[-*+] /.test(l);
  const isNumber = (l: string) => /^\s*\d+[.)] /.test(l);
  const all = block.every((l) => (kind === 'bullets' ? isBullet(l) : isNumber(l)));
  const bare = (l: string) => l.replace(/^(\s*)([-*+]|\d+[.)]) /, '$1');
  const out = block.map((l, i) => (all ? bare(l) : `${kind === 'bullets' ? '- ' : `${i + 1}. `}${bare(l)}`)).join('\n');
  return { text: text.slice(0, from) + out + text.slice(to), start: from === s && e === s ? from + out.length : from, end: from + out.length };
}

export function applyFormat(text: string, s: number, e: number, f: MdFormat): Edit {
  switch (f) {
    case 'bold':
      return wrap(text, s, e, '**', 'bold text');
    case 'italic':
      return wrap(text, s, e, '*', 'italic text');
    case 'code':
      return wrap(text, s, e, '`', 'code');
    case 'link': {
      const sel = text.slice(s, e) || 'link text';
      const looksUrl = /^https?:\/\/\S+$/.test(sel);
      const out = looksUrl ? `[link text](${sel})` : `[${sel}](https://)`;
      // Select what still needs typing: the URL, or the text when a URL was selected.
      const start = looksUrl ? s + 1 : s + sel.length + 3;
      const end = looksUrl ? s + 10 : s + out.length - 1;
      return { text: text.slice(0, s) + out + text.slice(e), start, end };
    }
    default:
      return lines(text, s, e, f);
  }
}

/** Enter at the end of a list item continues the list; on an empty item it ends it. */
export function continueList(text: string, s: number, e: number): Edit | null {
  if (s !== e) return null;
  const from = text.lastIndexOf('\n', s - 1) + 1;
  const line = text.slice(from, s);
  const m = /^(\s*)([-*+]|(\d+)([.)]))( \[[ x]\])? (.*)$/.exec(line);
  if (!m) return null;
  if (!m[6]!.trim() && text.slice(s, text.indexOf('\n', s) < 0 ? text.length : text.indexOf('\n', s)).trim() === '') {
    // An empty item: end the list (remove the marker).
    return { text: text.slice(0, from) + text.slice(s), start: from, end: from };
  }
  const marker = m[3] ? `${Number(m[3]) + 1}${m[4]}` : m[2];
  const ins = `\n${m[1]}${marker}${m[5] ? ' [ ]' : ''} `;
  return { text: text.slice(0, s) + ins + text.slice(e), start: s + ins.length, end: s + ins.length };
}

/** The shortcut for a key press, if any. */
export function shortcut(e: KeyboardEvent): MdFormat | null {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return null;
  const k = e.key.toLowerCase();
  if (!e.shiftKey && k === 'b') return 'bold';
  if (!e.shiftKey && k === 'i') return 'italic';
  if (!e.shiftKey && k === 'k') return 'link';
  if (!e.shiftKey && k === 'e') return 'code';
  if (e.shiftKey && (e.code === 'Digit8' || k === '*')) return 'bullets';
  if (e.shiftKey && (e.code === 'Digit7' || k === '&')) return 'numbers';
  return null;
}
