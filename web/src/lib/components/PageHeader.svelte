<script lang="ts">
  import type { Snippet } from 'svelte';

  // Every page uses this layout: breadcrumb, title with status and details, and actions — one
  // primary button and a "More" menu. Actions sit beside the title when there's room, below it
  // on a phone; the order is the same either way.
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
  <div class="page-main">
    <div class="page-heading">
      <div class="page-title-row">
        <h1 class="page-title">{title}</h1>
        {#if status}<div class="page-status">{@render status()}</div>{/if}
      </div>
      {#if meta}<div class="page-meta">{@render meta()}</div>{/if}
    </div>
    {#if actions}<div class="page-actions">{@render actions()}</div>{/if}
  </div>
</header>
