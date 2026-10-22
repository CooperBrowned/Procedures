// EDIT-05/06, SEC-03: CommonMark + GFM tables + task-list display. Raw HTML is never rendered,
// links allow only http(s) and mailto, images only our own authenticated image URLs, and the
// output passes through DOMPurify with an allowlist before it reaches the page.

import DOMPurify from 'dompurify';
import MarkdownIt from 'markdown-it';

const md = new MarkdownIt({ html: false, linkify: true, typographer: false });

const SAFE_LINK = /^(https?:|mailto:)/i;
const OUR_IMAGE = /^\/api\/images\/sha256:[0-9a-f]{64}$/;

md.validateLink = (url: string) => SAFE_LINK.test(url.trim()) || OUR_IMAGE.test(url.trim());

// Task lists: "- [ ] x" / "- [x] x" become disabled checkboxes (display only).
md.core.ruler.after('inline', 'task-lists', (state) => {
  const tokens = state.tokens;
  for (let i = 2; i < tokens.length; i++) {
    const inline = tokens[i]!;
    if (inline.type !== 'inline' || tokens[i - 1]!.type !== 'paragraph_open' || tokens[i - 2]!.type !== 'list_item_open') continue;
    const m = /^\[([ xX])\]\s+/.exec(inline.content);
    if (!m || !inline.children?.length) continue;
    const first = inline.children[0]!;
    first.content = first.content.replace(/^\[([ xX])\]\s+/, '');
    const box = new state.Token('html_inline', '', 0);
    box.content = `<input type="checkbox" disabled${m[1] !== ' ' ? ' checked' : ''}> `;
    inline.children.unshift(box);
    tokens[i - 2]!.attrJoin('class', 'task-item');
  }
});

// html: false escapes user HTML; this rule only emits our own checkbox tokens above.
md.renderer.rules.html_inline = (tokens, idx) => tokens[idx]!.content;

// Safe output from markdown-it itself; DOMPurify below is a second layer.
const defaultLinkOpen = md.renderer.rules.link_open ?? ((tokens, idx, options, _env, self) => self.renderToken(tokens, idx, options));
md.renderer.rules.link_open = (tokens, idx, options, env, self) => {
  const t = tokens[idx]!;
  if (!SAFE_LINK.test(String(t.attrGet('href') ?? ''))) t.attrs = (t.attrs ?? []).filter(([k]) => k !== 'href');
  t.attrSet('target', '_blank');
  t.attrSet('rel', 'noopener noreferrer');
  return defaultLinkOpen(tokens, idx, options, env, self);
};
const defaultImage = md.renderer.rules.image!;
md.renderer.rules.image = (tokens, idx, options, env, self) => {
  const t = tokens[idx]!;
  if (!OUR_IMAGE.test(String(t.attrGet('src') ?? ''))) return '';
  t.attrSet('loading', 'lazy');
  return defaultImage(tokens, idx, options, env, self);
};

DOMPurify.addHook('afterSanitizeAttributes', (node) => {
  if (node.tagName === 'A') {
    const href = node.getAttribute('href') ?? '';
    if (!SAFE_LINK.test(href)) node.removeAttribute('href');
    node.setAttribute('target', '_blank');
    node.setAttribute('rel', 'noopener noreferrer');
  }
  if (node.tagName === 'IMG') {
    const src = node.getAttribute('src') ?? '';
    if (!OUR_IMAGE.test(src)) node.removeAttribute('src');
    node.setAttribute('loading', 'lazy');
  }
});

const ALLOWED_TAGS = [
  'p', 'br', 'hr', 'strong', 'em', 's', 'del', 'code', 'pre', 'blockquote',
  'ul', 'ol', 'li', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6',
  'table', 'thead', 'tbody', 'tr', 'th', 'td', 'a', 'img', 'input',
];
const ALLOWED_ATTR = ['href', 'src', 'alt', 'title', 'type', 'checked', 'disabled', 'class', 'start', 'align', 'target', 'rel', 'loading'];

export function renderMarkdown(source: string): string {
  return DOMPurify.sanitize(md.render(source), { ALLOWED_TAGS, ALLOWED_ATTR, ALLOW_DATA_ATTR: false });
}

/** URL for an uploaded image (IMG-07: served only through the Worker). */
export const imageUrl = (sha256: string) => `/api/images/${sha256}`;
