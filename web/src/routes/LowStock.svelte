<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import { onDestroy } from 'svelte';
  import { isNoAccess, workspaces, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { FORMS, inventory, projectionText, type LowStockRow } from '../lib/inventory/api';
  import InvNav from '../lib/inventory/InvNav.svelte';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import { navigate } from '../lib/router.svelte';

  // STK-14: parts at or below their minimum, then the ones with a minimum that are still above
  // it, each with when it's projected to get there.
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let data = $state<{ low: LowStockRow[]; watch: LowStockRow[] } | null>(null);
  let error = $state('');
  let noAccess = $state(false);

  // svelte-ignore state_referenced_locally
  const live = new InventoryLive(id);
  // svelte-ignore state_referenced_locally
  const api = inventory(id);
  onDestroy(() => live.close());

  async function load() {
    try {
      [ws, data] = await Promise.all([workspaces.get(id), api.lowStock()]);
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  savedFirst(load);
  const off = live.on({ stock: load, parts: load });
  onDestroy(off);
  const unit = (r: LowStockRow) => FORMS.find((f) => f.value === r.part.form)?.unit ?? 'ea';
  const q = (r: LowStockRow, v: string) => (unit(r) === 'ea' ? v : `${v} ${unit(r)}`);
  // low-stock: the number to buy is what people come for, so say it ("10 short") instead of making
  // them subtract; "At or below the minimum" repeats the section heading.
  const short = (r: LowStockRow) => {
    const n = Number(r.min_qty) - Number(r.available);
    return n > 0 ? String(Math.round(n * 1000) / 1000) : null;
  };
  const projection = (r: LowStockRow) => (r.projection?.kind === 'below' ? '' : projectionText(r.projection));
</script>

{#snippet rows(list: LowStockRow[], label: string)}
  <ul class="items card" aria-label={label}>
    {#each list as r (r.part.id)}
      <li>
        <a class="item" href={`/w/${id}/parts/${r.part.id}`} onclick={navigate}>
          <span class="item-text">
            <span class="item-title-line"><span class="item-name">{r.part.name}</span> <span class="mono small">{r.part.ipn}</span></span>
            <span class="item-meta">{#if short(r)}<strong>{q(r, short(r)!)} short</strong>{' · '}{/if}{q(r, r.available)} available · minimum {q(r, r.min_qty)}{#if projection(r)}{' · '}{projection(r)}{/if}</span>
          </span>
        </a>
      </li>
    {/each}
  </ul>
{/snippet}

{#if noAccess}
  <section class="stack"><PageHeader title="No access" /><p>You’re not a member of this workspace, or it doesn’t exist.</p></section>
{:else if !data}
  <section class="stack"><LoadState {error} onretry={load} /></section>
{:else}
  <section class="stack">
    <PageHeader title="Low stock">
      {#snippet crumbs()}
        <nav class="crumbs small" aria-label="Location">
          <a href={`/w/${id}/stock`} onclick={navigate}>Stock</a>
        </nav>
      {/snippet}
    </PageHeader>
    <InvNav workspaceId={id} current="low-stock" />
    <h2>At or below the minimum</h2>
    {#if data.low.length}{@render rows(data.low, 'Low stock')}{:else}<p class="card empty muted">Nothing is low.</p>{/if}
    {#if data.watch.length}
      <h2>Watching</h2>
      {@render rows(data.watch, 'Parts with a minimum')}
    {/if}
    <p class="small muted">Set a part’s minimum stock on its page. “Reaches the minimum around…” is projected from the last 90 days of uses and stocktakes (it needs at least 3).</p>
  </section>
{/if}
