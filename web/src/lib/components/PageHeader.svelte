<script lang="ts">
  import type { Snippet } from 'svelte';

  // Every page uses this layout: breadcrumb, title with status, then actions — one primary button
  // and a "More" menu — in the same order on phone and desktop.
  let {
    title,
    crumbs,
    meta,
    status,
    actions,
  }: { title: string; crumbs?: Snippet; meta?: Snippet; status?: Snippet; actions?: Snippet } = $props();
</script>

<header class="page-head">
  {#if crumbs}{@render crumbs()}{/if}
  <div class="page-title-row">
    <h1 class="page-title">{title}</h1>
    {#if status}<div class="page-status">{@render status()}</div>{/if}
  </div>
  {#if meta}<div class="muted small page-meta">{@render meta()}</div>{/if}
  {#if actions}<div class="page-actions">{@render actions()}</div>{/if}
</header>
