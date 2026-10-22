// @vitest-environment happy-dom
import { describe, expect, it } from 'vitest';
import { renderMarkdown } from './markdown';

describe('Markdown rendering (EDIT-05/06)', () => {
  it('renders GFM tables, emphasis and task lists', () => {
    const html = renderMarkdown('**bold**\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n- [x] done\n- [ ] todo');
    expect(html).toContain('<strong>bold</strong>');
    expect(html).toContain('<table>');
    expect(html).toMatch(/<input[^>]*type="checkbox"[^>]*checked/);
  });

  it('neutralizes scripts, event handlers and javascript: links', () => {
    const html = renderMarkdown('<script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n[x](javascript:alert(1))\n\n[ok](https://example.com)');
    expect(html).not.toContain('<script');
    expect(html).not.toMatch(/<img[^>]*onerror/);
    expect(html).not.toContain('href="javascript:');
    expect(html).toContain('href="https://example.com"');
    expect(html).toContain('rel="noopener noreferrer"');
  });

  it('only shows our own images', () => {
    const ours = `/api/images/sha256:${'a'.repeat(64)}`;
    expect(renderMarkdown(`![ok](${ours})`)).toContain(`src="${ours}"`);
    expect(renderMarkdown('![tracker](https://evil.example/pixel.png)')).not.toContain('evil.example');
  });
});
