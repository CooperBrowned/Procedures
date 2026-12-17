<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { Member } from '../api';
  import Dialog from '../components/Dialog.svelte';
  import { navigate } from '../router.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import AddStockDialog from './AddStockDialog.svelte';
  import { amountText, inventory, money, projectionText, runoutText, STATUS_LABEL, type HistView, type Location, type Part, type PartStock } from './api';
  import type { InventoryLive } from './live.svelte';
  import StockHistory from './StockHistory.svelte';
  import { blankFrom, blankText, pieceCode, sizeText, type Blank } from './raw';
  import SizeFields from './SizeFields.svelte';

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

  // RAW-08: raw material's pieces, optionally only those a blank fits.
  const shape = $derived(part.kind === 'raw' ? (part.shape ?? null) : null);
  let fitsOpen = $state(false);
  let fitsMm = $state<Record<string, string | null>>({});
  let fits = $state<Blank | null>(null);
  function findFits(e: SubmitEvent) {
    e.preventDefault();
    fits = shape ? blankFrom(shape, fitsMm) : null;
    load();
  }
  function clearFits() {
    fits = null;
    fitsOpen = false;
    load();
  }

  async function load() {
    try {
      stock = await api.partStock(part.id, fits ? { fits: JSON.stringify(fits) } : {});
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
  const u = (q: string) => (shape ? `${q} piece${q === '1' ? '' : 's'}` : amountText(q, unit, part));
  const stockable = $derived(!part.is_mix && !part.void);
</script>

{#if stockable}
  <section class="stack-tight" aria-labelledby="stock-heading">
    <div class="row wrap">
      <h2 class="grow" id="stock-heading">Stock</h2>
      {#if shape && stock && (stock.items.length || fits)}<button class="button small" aria-expanded={fitsOpen} onclick={() => (fitsOpen = !fitsOpen)}>Find a size</button>{/if}
      {#if stock && (stock.items.length || history)}<button class="button small" onclick={openHistory}>Stock history</button>{/if}
      {#if canEdit}<button class="button small primary" onclick={startAdd}>Add stock</button>{/if}
    </div>
    {#if !stock}
      {#if error}<p class="error" role="alert">{error}</p>{:else}<p class="muted small">Loading…</p>{/if}
    {:else}
      {#if shape && fitsOpen}
        <form class="card stack-tight" onsubmit={findFits} aria-label="Find pieces that fit">
          <SizeFields {shape} bind:values={fitsMm} legend="What you need to cut" />
          <div class="row wrap">
            <button class="button primary small">Find pieces</button>
            {#if fits}<button type="button" class="button small" onclick={clearFits}>Show all</button>{/if}
          </div>
        </form>
      {/if}
      {#if fits}<p class="small" role="status" data-testid="fits">Pieces that fit {blankText(fits)}: {stock.items.length || 'none'}.</p>{/if}
      <p class="stock-summary">
        <strong data-testid="available">{u(stock.available)}</strong> available
        {#if stock.value && stock.value !== '0'}<span class="muted">{' · '}worth {stock.value_estimated ? 'about ' : ''}{money(stock.value)}{#if stock.value_estimated}{' '}<span title="Stock added without a price paid is counted at the part’s estimated price">(includes estimated prices)</span>{/if}</span>{/if}
        {#if stock.min_qty}<span class="muted">{' · '}minimum {u(stock.min_qty)}</span>{/if}
      </p>
      {#if stock.projection}
        <p class="small" class:low-note={stock.projection.kind === 'below'}>{projectionText(stock.projection)}</p>
      {/if}
      {#if stock.items.length && !shape}<p class="small" data-testid="runout">{runoutText(stock.runout)}</p>{/if}
      {#if stock.items.length}
        <ul class="list card stock-items">
          {#each stock.items as v (v.item.id)}
            <li>
              <a class="row wrap" href={`/w/${workspaceId}/stock/${v.item.id}`} onclick={navigate}>
                {#if [v.item.filed && v.filed_code, pieceCode(v.item)].some(Boolean)}<span class="mono">{[v.item.filed && v.filed_code, pieceCode(v.item)].filter(Boolean).join(' · ')}</span>{/if}{#if v.item.name}<span class="item-name" data-testid="item-name">{v.item.name}</span>{/if}
                {#if v.letter}<span class="tag">Rev {v.letter}</span>{/if}
                <span>{u(v.item.qty)}</span>
                {#if v.item.size}<span class="piece-size" data-testid="piece-size">{v.item.qty === '1' ? '' : 'each '}{sizeText(v.item.size)}</span>{/if}{#if v.item.filed?.reserved}<span class="tag reserved" data-testid="piece-reserved" title="Only parts filed in {v.filed_names?.join(' › ')} can use it">Reserved: {v.filed_names?.at(-1) ?? ''}</span>{/if}
                {#if v.yield}<span class="tag" title="Blanks one piece gives, with the kerf">{v.yield_exact ? '' : 'about '}{v.yield} per piece</span>{/if}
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
