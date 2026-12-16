import { library, workspaces, type WorkspaceSummary, type WsInfo } from '../api';
import { readCached } from '../offline/cache';

// docs/ui-flows/navigation.md §1: the app is always in a workspace, the "current" one. It's the
// workspace of the page you're on, else the one you last used on this device.

const LAST = 'procedures.lastWorkspace';

function readLast(): string | null {
  try {
    return localStorage.getItem(LAST);
  } catch {
    return null;
  }
}

class CurrentWorkspace {
  /** My workspaces (null until loaded). Read through the device cache, so it works offline. */
  list = $state<WorkspaceSummary[] | null>(null);
  /** The workspace shown in the switcher and tabs. */
  id = $state<string | null>(readLast());
  /** Looking at something shared with me from a workspace I'm not in (§1): no tabs. */
  outside = $state(false);
  /** How many procedures are shared with me from outside my workspaces. */
  sharedCount = $state(0);
  private loading: Promise<void> | null = null;

  /** Live (not archived) workspaces: team ones by name, then Personal (the server's order). */
  get live(): WorkspaceSummary[] {
    return (this.list ?? []).filter((w) => !w.archived);
  }

  get ws(): WorkspaceSummary | null {
    return (this.list ?? []).find((w) => w.id === this.id) ?? null;
  }

  get personal(): WorkspaceSummary | null {
    return this.live.find((w) => w.personal) ?? null;
  }

  load(force = false): Promise<void> {
    if (this.loading && !force) return this.loading;
    let answered = false;
    const shared = library
      .shared()
      .then((l) => (this.sharedCount = l.procedures.length))
      .catch(() => {});
    const mine = workspaces
      .list()
      .then((l) => {
        this.list = l;
      })
      .catch(() => {
        this.list ??= [];
      })
      .finally(() => (answered = true));
    // NFR-06: the switcher and tabs show from what's saved here while the server answers.
    if (this.list === null)
      readCached<WorkspaceSummary[]>('/api/workspaces')
        .then((saved) => {
          if (saved && !answered && this.list === null) this.list = saved;
        })
        .catch(() => {});
    this.loading = Promise.all([mine, shared]).then(() => {});
    return this.loading;
  }

  /** Loads, and resolves as soon as the list is known: saved on this device, else from the server. */
  quick(force = false): Promise<void> {
    const asked = this.load(force);
    if (this.list) return Promise.resolve();
    return readCached<WorkspaceSummary[]>('/api/workspaces')
      .catch(() => undefined)
      .then((saved) => {
        if (saved && this.list === null) this.list = saved;
        // Nowhere to go from what's saved: wait for the server (Shared with me, or Welcome).
        return this.list && this.home() ? undefined : asked;
      });
  }

  /** A page in workspace `id` is open: it becomes current and is remembered on this device. */
  visit(id: string) {
    this.id = id;
    this.outside = false;
    try {
      localStorage.setItem(LAST, id);
    } catch {
      // private browsing: just not remembered
    }
  }

  /** An item page (procedure, run) learned its workspace. */
  visitItem(ws: WsInfo | null | undefined) {
    if (ws?.role) this.visit(ws.id);
    else if (ws) this.outside = true;
  }

  /** Forget a workspace I can no longer use (left, removed, archived). */
  forget(id: string) {
    if (this.id === id) this.id = null;
    if (readLast() === id) {
      try {
        localStorage.removeItem(LAST);
      } catch {
        // nothing to do
      }
    }
    void this.load(true);
  }

  /**
   * Where "/" goes (§5): the workspace last used here if I'm still in it, else the one I joined
   * most recently, else null (Welcome, or Shared with me).
   */
  home(): string | null {
    const live = this.live;
    if (!live.length) return null;
    const last = readLast();
    const pick = live.find((w) => w.id === last) ?? [...live].sort((a, b) => b.joined_ms - a.joined_ms)[0]!;
    return `/w/${pick.id}`;
  }
}

export const current = new CurrentWorkspace();

/** The workspace a path is in, when the path says so (`/w/:id/…`). */
export function workspaceOfPath(path: string): string | null {
  const m = /^\/w\/([^/]+)/.exec(path);
  return m ? decodeURIComponent(m[1]!) : null;
}

export type WsTab = 'home' | 'procedures' | 'runs' | 'parts' | 'stock' | 'more';

/** Which workspace tab a path belongs under (§3), or null for pages outside the tabs. */
export function tabOfPath(path: string): WsTab | null {
  if (/^\/(p|f)\//.test(path)) return 'procedures';
  if (/^\/r\//.test(path)) return 'runs';
  const m = /^\/w\/[^/]+(?:\/([^/]+))?/.exec(path);
  if (!m) return null;
  switch (m[1]) {
    case undefined:
      return 'home';
    case 'procedures':
      return 'procedures';
    case 'runs':
      return 'runs';
    case 'parts':
      return 'parts';
    case 'stock':
    case 'locations':
    case 'low-stock':
      return 'stock';
    case 'members':
    case 'categories':
    case 'settings':
      return 'more';
    default:
      return null;
  }
}

/** The same tab in another workspace, so switching keeps your place (§1). */
export function sameTabIn(id: string, path: string): string {
  switch (tabOfPath(path)) {
    case 'procedures':
      return `/w/${id}/procedures`;
    case 'runs':
      return `/w/${id}/runs`;
    case 'parts':
      return `/w/${id}/parts`;
    case 'stock':
      return `/w/${id}/stock`;
    default:
      return `/w/${id}`;
  }
}
