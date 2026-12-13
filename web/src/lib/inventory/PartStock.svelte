<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { Member } from '../api';
  import Dialog from '../components/Dialog.svelte';
  import { navigate } from '../router.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import AddStockDialog from './AddStockDialog.svelte';
  import { inventory, money, projectionText, runoutText, STATUS_LABEL, type HistView, type Location, type Part, type PartStock } from './api';
  import type { InventoryLive } from './live.svelte';
  import StockHistory from './StockHistory.svelte';

  // §24 on a part's page: what's on hand where, its value, the low-stock projection (STK-14),
  // Add stock (STK-08) and the part's stock history (STK-12).
  let { live, workspaceId, part, unit, canEdit, members }: { live: InventoryLive; workspaceId: string; part: Part; unit: string; canEdit: boolean; members: Member[] } = $props();

  // svelte-ignore state_referenced_locally
  const api = inventory(workspaceId);
  let stock = $state<PartStock | null>(null);
  let locations = $state<Location[]>([]);
  let adding = $state(false);
  let showHistory = $state(false);
  let history = $state<HistView[] | null>(null);
  let error = $state('');

  async function load() {
    try {
      stock = await api.partStock(part.id);
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    void part.id;
    load();
  });
  // svelte-ignore state_referenced_locally
  const off = live.on({
    stock: (parts) => {
      if (parts.includes(part.id)) {
        load();
        if (showHistory) openHistory();
      }
    },
    locations: () => loadLocations(),
  });
  onDestroy(off);

  async function loadLocations() {
    locations = (await api.locations()).locations.map((l) => l.location);
  }
  async function startAdd() {
    // Offline the locations can't load: say so instead of doing nothing (add-stock-that-arrived.md).
    try {
      await loadLocations();
    } catch {
      feedback.toast('Adding stock needs a connection.', 'error');
      return;
    }
    adding = true;
  }
  async function openHistory() {
    showHistory = true;
    history = await api.partStockHistory(part.id).catch(() => []);
  }
  const u = (q: string) => (unit === 'ea' ? q : `${q} ${unit}`);
  const stockable = $derived(!part.is_mix && !part.void);
</script>

{#if stockable}
  <section class="stack-tight" aria-labelledby="stock-heading">
    <div class="row wrap">
      <h2 class="grow" id="stock-heading">Stock</h2>
      {#if stock && (stock.items.length || history)}<button class="button small" onclick={openHistory}>Stock history</button>{/if}
      {#if canEdit}<button class="button small primary" onclick={startAdd}>Add stock</button>{/if}
    </div>
    {#if !stock}
      {#if error}<p class="error" role="alert">{error}</p>{:else}<p class="muted small">Loading…</p>{/if}
    {:else}
      <p class="stock-summary">
        <strong data-testid="available">{u(stock.available)}</strong> available
        {#if stock.value && stock.value !== '0'}<span class="muted">{' · '}worth {money(stock.value)}</span>{/if}
        {#if stock.min_qty}<span class="muted">{' · '}minimum {u(stock.min_qty)}</span>{/if}
      </p>
      {#if stock.projection}
        <p class="small" class:low-note={stock.projection.kind === 'below'}>{projectionText(stock.projection)}</p>
      {/if}
      {#if stock.items.length}<p class="small" data-testid="runout">{runoutText(stock.runout)}</p>{/if}
      {#if stock.items.length}
        <ul class="list card stock-items">
          {#each stock.items as v (v.item.id)}
            <li>
              <a class="row wrap" href={`/w/${workspaceId}/stock/${v.item.id}`} onclick={navigate}>
                <span class="mono">{v.item.serial ?? v.item.lot ?? 'Untracked'}</span>
                {#if v.letter}<span class="tag">Rev {v.letter}</span>{/if}
                <span>{u(v.item.qty)}</span>
                <span class="small muted grow">{v.location?.join(' › ') ?? (v.item.status === 'installed' ? 'Installed' : '')}</span>
                {#if v.item.status !== 'ok'}<span class="tag" class:tag-warn={v.item.status === 'damaged'}>{STATUS_LABEL[v.item.status]}</span>{/if}
                {#if v.item.expiry}<span class="small" class:low-note={v.item.expiry < new Date().toISOString().slice(0, 10)}>exp. {v.item.expiry}</span>{/if}
              </a>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="muted small">None in stock.</p>
      {/if}
    {/if}
  </section>

  {#if canEdit}
    <AddStockDialog
      bind:open={adding}
      {workspaceId}
      {part}
      {unit}
      next={stock?.next ?? null}
      {locations}
      onadded={() => load()}
    />
  {/if}
  <Dialog bind:open={showHistory} title={`Stock history: ${part.name}`}>
    {#if history === null}<p class="muted">Loading…</p>{:else}<StockHistory {workspaceId} rows={history} {members} filename={`${part.name}-stock-history.csv`} />{/if}
  </Dialog>
{/if}
