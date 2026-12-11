<script lang="ts">
  import { inventory, type GenNode, type ItemView, type TraceNode } from '../inventory/api';
  import TraceTree from './TraceTree.svelte';

  // TRC-02/03 on a stock item's page, loaded when opened.
  let { workspaceId, item }: { workspaceId: string; item: ItemView } = $props();
  let made = $state<GenNode | null>(null);
  let went = $state<{ lot: string | null; roots: TraceNode[]; truncated: boolean } | null>(null);
  let error = $state('');

  async function load(which: 'made' | 'went', open: boolean) {
    if (!open) return;
    error = '';
    try {
      if (which === 'made') made = await inventory(workspaceId).genealogy(item.item.id);
      else went = await inventory(workspaceId).trace(item.item.id);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const nothingWent = $derived(went !== null && went.roots.every((r) => !r.used_in?.length && !r.installed_in));
  const nothingMade = $derived(made !== null && !made.run_id && !made.installed?.length);
</script>

<details class="card trace" ontoggle={(e) => load('made', (e.currentTarget as HTMLDetailsElement).open)}>
  <summary>What went into it</summary>
  {#if made === null}<p class="muted small">Loading…</p>
  {:else if nothingMade}<p class="muted small">It wasn’t made by a run here, and nothing is installed in it.</p>
  {:else}<TraceTree node={made} {workspaceId} mode="made" />{/if}
</details>
<details class="card trace" ontoggle={(e) => load('went', (e.currentTarget as HTMLDetailsElement).open)}>
  <summary>Where {item.item.lot ? `lot ${item.item.lot}` : 'it'} went</summary>
  {#if went === null}<p class="muted small">Loading…</p>
  {:else if nothingWent}<p class="muted small">It hasn’t been used in a run or installed in anything.</p>
  {:else}
    {#if went.roots.length > 1}<p class="small muted">The lot is in {went.roots.length} items.</p>{/if}
    {#each went.roots as r (r.item.id)}<TraceTree node={r} {workspaceId} mode="went" />{/each}
    {#if went.truncated}<p class="small muted">Only the first 500 items are shown.</p>{/if}
  {/if}
</details>
{#if error}<p class="error small" role="alert">{error}</p>{/if}
