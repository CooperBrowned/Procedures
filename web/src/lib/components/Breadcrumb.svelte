<script lang="ts">
  import type { Crumb } from '../api';
  import { navigate } from '../router.svelte';

  // Only folders the viewer can open are listed (SHR-04); the server already filtered them.
  let { crumbs, ownedByMe, trail = [] }: { crumbs: Crumb[]; ownedByMe: boolean; trail?: { href: string; label: string }[] } = $props();

  const items = $derived([
    ...(crumbs.length === 0 ? [{ href: ownedByMe ? '/' : '/shared', label: ownedByMe ? 'My Procedures' : 'Shared with me' }] : []),
    ...crumbs.map((c) => ({ href: `/f/${c.id}`, label: c.name })),
    ...trail,
  ]);
</script>

<nav class="crumbs small" aria-label="Location">
  {#each items as item, i (item.href + i)}
    {#if i > 0}<span aria-hidden="true">›</span>{/if}
    <a href={item.href} onclick={navigate}>{item.label}</a>
  {/each}
</nav>
