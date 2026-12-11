<script lang="ts">
  import { navigate } from '../router.svelte';

  // The Stock tab's views (docs/ui-flows/navigation.md §3): everything, by location, and what's low.
  // Parts has its own tab now.
  let { workspaceId, current }: { workspaceId: string; current: 'stock' | 'locations' | 'low-stock' | 'parts' } = $props();
  const links = [
    ['stock', 'All stock'],
    ['locations', 'By location'],
    ['low-stock', 'Low stock'],
  ] as const;
</script>

{#if current !== 'parts'}
  <nav class="inv-nav" aria-label="Stock views">
    {#each links as [key, label] (key)}
      <a href={`/w/${workspaceId}/${key}`} onclick={navigate} aria-current={current === key ? 'page' : undefined}>{label}</a>
    {/each}
  </nav>
{/if}
