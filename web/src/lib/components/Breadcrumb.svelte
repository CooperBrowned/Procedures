<script lang="ts">
  import type { Crumb, WsInfo } from '../api';
  import { navigate } from '../router.svelte';
  import { current } from '../workspace/current.svelte';

  // Only folders the viewer can open are listed (SHR-04); the server already filtered them.
  // Members start the trail at the Procedures tab (the workspace is in the switcher,
  // docs/ui-flows/navigation.md §6); everyone else at Shared with me.
  let {
    crumbs,
    workspace = null,
    trail = [],
  }: { crumbs: Crumb[]; workspace?: WsInfo | null; trail?: { href: string; label: string }[] } = $props();

  const root = $derived.by(() => {
    if (workspace?.role) return { href: `/w/${workspace.id}/procedures`, label: 'Procedures' };
    return crumbs.length === 0 ? { href: '/shared', label: 'Shared with me' } : null;
  });

  // Every page with a breadcrumb is an item page: opening it makes its workspace current (§1).
  $effect(() => {
    current.visitItem(workspace);
  });

  const items = $derived([...(root ? [root] : []), ...crumbs.map((c) => ({ href: `/f/${c.id}`, label: c.name })), ...trail]);
</script>

<nav class="crumbs small" aria-label="Location">
  {#each items as item, i (item.href + i)}
    {#if i > 0}<span aria-hidden="true">›</span>{/if}
    <a href={item.href} onclick={navigate}>{item.label}</a>
  {/each}
</nav>
