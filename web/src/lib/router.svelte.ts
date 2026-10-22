// Minimal history-API router.

export { matchPath, type Params } from './paths';

class Router {
  path = $state(location.pathname);

  constructor() {
    addEventListener('popstate', () => (this.path = location.pathname));
  }

  go(to: string) {
    if (to === this.path) return;
    history.pushState(null, '', to);
    this.path = to;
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
