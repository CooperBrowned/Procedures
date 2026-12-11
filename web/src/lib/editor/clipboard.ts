// EDIT-19: copying steps carries a structured copy (inside text/html) and readable Markdown
// (text/plain) in the Appendix A format, so pasting into a text editor gives Markdown.

import type { NodeDef, VerificationDef } from './content';

const ATTR = 'data-procedures-clipboard';

function verifyBlock(vs: VerificationDef[]): string {
  if (!vs.length) return '';
  const lines = vs.flatMap((v) => {
    const out = [`- type: ${v.kind.type}`, `  label: ${JSON.stringify(v.label)}`];
    if (v.kind.type === 'number') {
      if (v.kind.unit) out.push(`  unit: ${JSON.stringify(v.kind.unit)}`);
      if (v.kind.min) out.push(`  min: ${v.kind.min}`);
      if (v.kind.max) out.push(`  max: ${v.kind.max}`);
      if (v.kind.target) out.push(`  target: ${v.kind.target}`);
      if (v.kind.decimals !== null) out.push(`  decimals: ${v.kind.decimals}`);
    }
    out.push(`  optional: ${v.optional}`);
    return out;
  });
  return ['```verify', ...lines, '```'].join('\n');
}

/** Appendix A Markdown for a list of steps (or substeps), numbered from `start`. */
export function nodesToMarkdown(nodes: NodeDef[], start = 1, prefix = '', level = 2): string {
  return nodes
    .map((n, i) => {
      const num = `${prefix}${start + i}`;
      const parts = [`${'#'.repeat(level)} ${num}. ${n.title || 'Untitled'}`];
      if (n.instructions.trim()) parts.push(n.instructions.trim());
      const block = verifyBlock(n.verifications);
      if (block) parts.push(block);
      if (n.children.length) parts.push(nodesToMarkdown(n.children, 1, `${num}.`, level + 1));
      return parts.join('\n\n');
    })
    .join('\n\n');
}

const escapeHtml = (s: string) => s.replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);

function encode(nodes: NodeDef[]): string {
  const bytes = new TextEncoder().encode(JSON.stringify({ format: 'procedures/clipboard-v1', nodes }));
  let s = '';
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s);
}

function decode(b64: string): NodeDef[] | null {
  try {
    const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    const data = JSON.parse(new TextDecoder().decode(bytes));
    return data?.format === 'procedures/clipboard-v1' && Array.isArray(data.nodes) ? (data.nodes as NodeDef[]) : null;
  } catch {
    return null;
  }
}

export async function copyNodes(nodes: NodeDef[]): Promise<void> {
  const markdown = nodesToMarkdown(nodes);
  const html = `<div ${ATTR}="${encode(nodes)}"><pre>${escapeHtml(markdown)}</pre></div>`;
  await navigator.clipboard.write([
    new ClipboardItem({ 'text/html': new Blob([html], { type: 'text/html' }), 'text/plain': new Blob([markdown], { type: 'text/plain' }) }),
  ]);
}

/** Steps from pasted HTML (ours), or null if the clipboard doesn't hold copied steps. */
export function nodesFromHtml(html: string): NodeDef[] | null {
  const m = new RegExp(`${ATTR}="([A-Za-z0-9+/=]+)"`).exec(html);
  return m ? decode(m[1]!) : null;
}

/** Try the async clipboard API (needs permission; may be unavailable on some phones). */
export async function readClipboardNodes(read?: ClipboardItems): Promise<NodeDef[] | null> {
  const items = read ?? (await navigator.clipboard.read());
  for (const item of items) {
    if (item.types.includes('text/html')) {
      const nodes = nodesFromHtml(await (await item.getType('text/html')).text());
      if (nodes) return nodes;
    }
  }
  return null;
}
