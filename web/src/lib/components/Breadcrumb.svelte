<script lang="ts">
  import type { WsInfo } from '../api';
  import type { TreeResponse } from '../inventory/api';
  import { categoryTree } from '../inventory/categories';
  import { pathOf } from '../inventory/api';
  import { navigate } from '../router.svelte';
  import { current } from '../workspace/current.svelte';

  // Members start the trail at the Procedures tab (the workspace is in the switcher,
  // docs/ui-flows/navigation.md §6), then the category it's filed under (PROC-03), each a link to
  // that category's procedures; everyone else starts at Shared with me (categories are the
  // workspace's).
  let {
    category = null,
    workspace = null,
    trail = [],
  }: { category?: string | null; workspace?: WsInfo | null; trail?: { href: string; label: string }[] } = $props();

  let tree = $state<TreeResponse | null>(null);
  $effect(() => {
    if (workspace?.role && category) categoryTree(workspace.id).then((t) => (tree = t));
  });

  const root = $derived(workspace?.role ? { href: `/w/${workspace.id}/procedures`, label: 'Procedures' } : { href: '/shared', label: 'Shared with me' });
  const filed = $derived(
    workspace?.role && tree && category ? pathOf(tree.tree, category).map((c) => ({ href: `/w/${workspace!.id}/procedures?category=${c.id}`, label: c.name })) : [],
  );

  // Every page with a breadcrumb is an item page: opening it makes its workspace current (§1).
  $effect(() => {
    current.visitItem(workspace);
  });

  const items = $derived([root, ...filed, ...trail]);
</script>

<nav class="crumbs small" aria-label="Location">
  {#each items as item, i (item.href + i)}
    {#if i > 0}<span aria-hidden="true">›</span>{/if}
    <a href={item.href} onclick={navigate}>{item.label}</a>
  {/each}
</nav>
