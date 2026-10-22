<script lang="ts">
  import type { Crumb } from '../api';
  import { navigate } from '../router.svelte';

  // Only folders the viewer can open are listed (SHR-04); the server already filtered them.
  let { crumbs, ownedByMe }: { crumbs: Crumb[]; ownedByMe: boolean } = $props();
</script>

<nav class="crumbs small" aria-label="Folder path">
  {#if crumbs.length === 0 && ownedByMe}
    <a href="/" onclick={navigate}>My Procedures</a>
  {:else if crumbs.length === 0}
    <a href="/shared" onclick={navigate}>Shared with me</a>
  {/if}
  {#each crumbs as c, i (c.id)}
    {#if i > 0}<span aria-hidden="true">›</span>{/if}
    <a href={`/f/${c.id}`} onclick={navigate}>{c.name}</a>
  {/each}
</nav>
