// Minimal history-API router.

import { confirmAction } from './ui/feedback.svelte';

export { matchPath, type Params } from './paths';

class Router {
  path = $state(location.pathname);
  search = $state(location.search);
  /** How many in-app pages are behind this one, so ‹ Back knows it won't leave the app. */
  depth = $state(0);
  /**
   * Set by a page with unsaved work: leaving it for another page asks first, and so does closing
   * the tab. (The browser's own Back button isn't stopped.)
   */
  unsaved: string | null = null;

  constructor() {
    const idx = (history.state as { idx?: number } | null)?.idx;
    if (typeof idx === 'number') this.depth = idx;
    else history.replaceState({ idx: 0 }, '');
    addEventListener('popstate', () => this.sync());
    addEventListener('beforeunload', (e) => {
      if (this.unsaved) e.preventDefault();
    });
  }

  private sync() {
    this.path = location.pathname;
    this.search = location.search;
    this.depth = (history.state as { idx?: number } | null)?.idx ?? 0;
  }

  /** Navigate to a same-origin path, optionally with a query string. */
  go(to: string, { replace = false } = {}) {
    const url = new URL(to, location.origin);
    if (url.pathname === this.path && url.search === this.search) return;
    const newPage = url.pathname !== this.path;
    if (newPage && this.unsaved) {
      const what = this.unsaved;
      confirmAction({ title: 'Leave without saving?', message: what, confirmLabel: 'Leave', cancelLabel: 'Stay', danger: true }).then((ok) => {
        if (!ok) return;
        this.unsaved = null;
        this.go(to, { replace });
      });
      return;
    }
    if (replace) history.replaceState({ idx: this.depth }, '', url.pathname + url.search);
    else history.pushState({ idx: this.depth + 1 }, '', url.pathname + url.search);
    this.sync();
    // A new page starts at the top; changing a filter or the step in view keeps your place.
    if (newPage || !replace) scrollTo(0, 0);
  }

  /** Back within the app, else to `fallback` (a page opened from a link has nothing behind it). */
  back(fallback: string) {
    if (this.depth > 0) history.back();
    else this.go(fallback, { replace: true });
  }

  param(name: string): string | null {
    return new URLSearchParams(this.search).get(name);
  }
}

export const router = new Router();

/** Use on `<a>` clicks so in-app links don't reload the page. */
export function navigate(e: MouseEvent) {
  const a = e.currentTarget as HTMLAnchorElement;
  if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || a.target) return;
  if (a.origin !== location.origin) return;
  e.preventDefault();
  router.go(a.pathname + a.search);
}
