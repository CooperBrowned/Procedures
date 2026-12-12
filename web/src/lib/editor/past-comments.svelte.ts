import { getContext, setContext } from 'svelte';
import { runsApi, type PastComment } from '../run/api';

// Comments from this procedure's earlier runs, by step, for the editor's step cards. Loaded once
// per editor; GETs are cached, so the last copy shows offline too.

const KEY = Symbol('pastComments');
export type PastCommentsFor = (nodeId: string) => PastComment[];

class PastComments {
  byNode = $state(new Map<string, PastComment[]>());

  async load(procedureId: string) {
    // Older runs are copied into the index a few at a time; ask again until they all are.
    for (let i = 0; i < 40; i++) {
      let res: { comments: PastComment[]; incomplete: boolean };
      try {
        res = await runsApi.pastComments(procedureId);
      } catch {
        return;
      }
      const m = new Map<string, PastComment[]>();
      for (const c of res.comments) m.set(c.node_id, [...(m.get(c.node_id) ?? []), c]);
      this.byNode = m;
      if (!res.incomplete) return;
    }
  }
}

/** In the editor: load the comments and hand them to every step card below. */
export function providePastComments(procedureId: string): PastCommentsFor {
  const p = new PastComments();
  const get: PastCommentsFor = (id) => p.byNode.get(id) ?? [];
  setContext<PastCommentsFor>(KEY, get);
  void p.load(procedureId);
  return get;
}

/** In a step card: this step's past comments, newest first (empty outside the editor). */
export function usePastComments(): PastCommentsFor {
  return getContext<PastCommentsFor | undefined>(KEY) ?? (() => []);
}
