<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import { onDestroy } from 'svelte';
  import { isNoAccess, workspaces, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import { amountText, inventory, money, runoutText, STATUS_LABEL, STOCK_SORTS, type PartDetail, type PartStock } from '../lib/inventory/api';
  import InvNav from '../lib/inventory/InvNav.svelte';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { pieceCode, sizeText } from '../lib/inventory/raw';
  import { setParam } from '../lib/urlstate';

  // STK-16: one row of the stock list opened: a part revision's serials, lots or places, with
  // its total and when it runs out. Keeps the list's filters, with a way to drop them. Live.
  let { id, partId }: { id: string; partId: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let part = $state<PartDetail | null>(null);
  let stock = $state<PartStock | null>(null);
  let error = $state('');
  let noAccess = $state(false);

  // svelte-ignore state_referenced_locally
  const live = new InventoryLive(id);
  // svelte-ignore state_referenced_locally
  const api = inventory(id);
  onDestroy(() => live.close());

  const rev = $derived(router.param('rev') ?? '');
  const location = $derived(router.param('location') ?? '');
  const status = $derived(router.param('status') ?? '');
  const q = $derived(router.param('q') ?? '');
  const sort = $derived(router.param('sort') ?? '');
  const filtered = $derived(!!(location || status || q));

  async function load() {
    try {
      const [w, p, s] = await Promise.all([workspaces.get(id), api.part(partId), api.partStock(partId, { rev, location, status, q, sort })]);
      [ws, part, stock] = [w, p, s];
      error = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    void [partId, rev, location, status, q, sort];
    savedFirst(load);
  });
  const off = live.on({ stock: (parts) => parts.includes(partId) && load(), locations: () => load() });
  onDestroy(off);

  const revision = $derived(part?.part.revisions.find((r) => r.id === rev) ?? null);
  const ipn = $derived(revision?.ipn ?? part?.summary.ipn ?? '');
  const u = (n: string) => (stock ? amountText(n, stock.unit, part?.part) : n);
  const listed = $derived(stock ? stock.items.reduce((a, v) => a + Number(v.item.qty), 0) : 0);
  function showAll() {
    const p = new URLSearchParams(rev ? { rev } : {});
    if (sort) p.set('sort', sort);
    const s = p.toString();
    router.go(`/w/${id}/stock/part/${partId}${s ? `?${s}` : ''}`);
  }
  const today = new Date().toISOString().slice(0, 10);
</script>

{#if noAccess}
  <section class="stack"><PageHeader title="No access" /><p>You’re not a member of this workspace, or it doesn’t exist.</p></section>
{:else if !part || !stock}
  <section class="stack"><LoadState {error} onretry={load} /></section>
{:else}
  <section class="stack">
    <PageHeader title={part.part.name}>
      {#snippet crumbs()}
        <nav class="crumbs small" aria-label="Location">
          <a href={`/w/${id}/stock`} onclick={navigate}>Stock</a>
        </nav>
      {/snippet}
      {#snippet meta()}
        <span class="mono">{ipn}</span>
        {#if revision}<span class="tag">Rev {revision.letter}</span>{/if}
      {/snippet}
      {#snippet actions()}
        <a class="button" href={`/w/${id}/parts/${partId}`} onclick={navigate}>Open part</a>
      {/snippet}
    </PageHeader>
    <InvNav workspaceId={id} current="stock" />

    <div class="card stack-tight stock-part-summary">
      <p class="stock-summary">
        <strong data-testid="available">{u(stock.available)}</strong> available
        {#if stock.value && stock.value !== '0'}<span class="muted">{' · '}worth {stock.value_estimated ? 'about ' : ''}{money(stock.value)}{#if stock.value_estimated}{' '}<span title="Stock added without a price paid is counted at the part’s estimated price">(includes estimated prices)</span>{/if}</span>{/if}
      </p>
      {#if !part.part.shape}<p class="small" data-testid="runout">{runoutText(stock.runout)}</p>{/if}
    </div>

    <div class="row wrap">
      {#if filtered}
        <p class="small grow">
          Only what matches the stock list’s filters{q ? ` (“${q}”)` : ''}: {u(String(listed))} in {stock.items.length} {stock.items.length === 1 ? 'item' : 'items'}.
          <button class="link-button" onclick={showAll}>Show all</button>
        </p>
      {:else}<span class="grow"></span>{/if}
      <SortSelect options={STOCK_SORTS} label="Sort stock" value={sort || 'location'} onchange={(v) => setParam('sort', v)} />
    </div>

    {#if stock.items.length}
      <ul class="list card stock-items" aria-label={part.part.tracking === 'serial' ? 'Serial numbers' : part.part.tracking === 'lot' ? 'Lots' : 'Places'}>
        {#each stock.items as v (v.item.id)}
          <li>
            <a class="row wrap" href={`/w/${id}/stock/${v.item.id}`} onclick={navigate}>
              {#if [v.item.filed && v.filed_code, pieceCode(v.item)].some(Boolean)}<span class="mono">{[v.item.filed && v.filed_code, pieceCode(v.item)].filter(Boolean).join(' · ')}</span>{/if}{#if v.item.name}<span class="item-name" data-testid="item-name">{v.item.name}</span>{/if}
              {#if v.letter && !revision}<span class="tag">Rev {v.letter}</span>{/if}
              <span>{v.item.size ? `${v.item.qty} piece${v.item.qty === '1' ? '' : 's'}` : u(v.item.qty)}</span>
              {#if v.item.size}<span class="piece-size">{v.item.qty === '1' ? '' : 'each '}{sizeText(v.item.size)}</span>{/if}{#if v.item.filed?.reserved}<span class="tag reserved" data-testid="piece-reserved" title="Only parts filed in {v.filed_names?.join(' › ')} can use it">Reserved: {v.filed_names?.at(-1) ?? ''}</span>{/if}
              <span class="small muted grow">{v.location?.join(' › ') ?? (v.item.status === 'installed' ? 'Installed' : '')}</span>
              {#if v.item.status !== 'ok'}<span class="tag" class:tag-warn={v.item.status === 'damaged'}>{STATUS_LABEL[v.item.status]}</span>{/if}
              {#if v.item.expiry}<span class="small" class:low-note={v.item.expiry < today}>exp. {v.item.expiry}</span>{/if}
            </a>
          </li>
        {/each}
      </ul>
      {#if stock.items.length >= 500}<p class="small muted">Showing the first 500.</p>{/if}
    {:else}
      <div class="card empty"><p class="muted">{filtered ? 'Nothing matches.' : 'None in stock.'}</p></div>
    {/if}
  </section>
{/if}
