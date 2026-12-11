<script lang="ts">
  import { navigate } from '../router.svelte';

  // The inventory sections of a workspace, shown under each inventory page's title.
  let { workspaceId, current }: { workspaceId: string; current: 'parts' | 'stock' | 'locations' | 'low-stock' } = $props();
  const links = [
    ['parts', 'Parts'],
    ['stock', 'Stock'],
    ['locations', 'Locations'],
    ['low-stock', 'Low stock'],
  ] as const;
</script>

<nav class="inv-nav" aria-label="Inventory">
  {#each links as [key, label] (key)}
    <a href={`/w/${workspaceId}/${key}`} onclick={navigate} aria-current={current === key ? 'page' : undefined}>{label}</a>
  {/each}
</nav>
