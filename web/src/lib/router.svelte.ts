// Minimal history-API router.

export { matchPath, type Params } from './paths';

class Router {
  path = $state(location.pathname);
  search = $state(location.search);

  constructor() {
    addEventListener('popstate', () => this.sync());
  }

  private sync() {
    this.path = location.pathname;
    this.search = location.search;
  }

  /** Navigate to a same-origin path, optionally with a query string. */
  go(to: string, { replace = false } = {}) {
    const url = new URL(to, location.origin);
    if (url.pathname === this.path && url.search === this.search) return;
    const newPage = url.pathname !== this.path;
    if (replace) history.replaceState(null, '', url.pathname + url.search);
    else history.pushState(null, '', url.pathname + url.search);
    this.sync();
    // A new page starts at the top; changing a filter or the step in view keeps your place.
    if (newPage || !replace) scrollTo(0, 0);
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
