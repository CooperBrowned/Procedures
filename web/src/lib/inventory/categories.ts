import { inventory, pathOf, type TreeResponse } from './api';

// PROC-03, RUN-24: procedures and runs are filed under their workspace's categories (the current
// year's tree, the one parts use). Pages that only name a category share one copy of the tree per
// workspace; the Procedures and Runs lists ask for a fresh one. Offline (inventory needs a
// connection) it's `null`, and categories just aren't named.

const trees = new Map<string, Promise<TreeResponse | null>>();

export function categoryTree(workspaceId: string, fresh = false): Promise<TreeResponse | null> {
  let t = trees.get(workspaceId);
  if (!t || fresh) {
    t = inventory(workspaceId)
      .tree()
      .catch(() => null);
    trees.set(workspaceId, t);
  }
  return t;
}

/** "Launch vehicle › Avionics", or '' for one the tree doesn't have (or no tree). */
export function categoryPath(tree: TreeResponse | null, id: string | null | undefined): string {
  if (!tree || !id) return '';
  return pathOf(tree.tree, id)
    .map((c) => c.name)
    .join(' › ');
}

/** Every category as a choice, in code order: "L-AV — Launch vehicle › Avionics". */
export function categoryChoices(tree: TreeResponse | null): { id: string; label: string }[] {
  if (!tree) return [];
  return tree.tree.categories
    .map((c) => ({ id: c.id, prefix: tree.info[c.id]?.prefix ?? '', label: categoryPath(tree, c.id) }))
    .sort((a, b) => a.prefix.localeCompare(b.prefix))
    .map((c) => ({ id: c.id, label: c.prefix ? `${c.prefix} — ${c.label}` : c.label }));
}
