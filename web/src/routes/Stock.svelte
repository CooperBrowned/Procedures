<script lang="ts">
  import { onDestroy } from 'svelte';
  import { isNoAccess, workspaces, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import AddStockFlow from '../lib/inventory/AddStockFlow.svelte';
  import ScanMove from '../lib/scan/ScanMove.svelte';
  import { inventory, locationOptions, STATUS_LABEL, STOCK_SORTS, type ItemView, type Location } from '../lib/inventory/api';
  import InvNav from '../lib/inventory/InvNav.svelte';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { setParam } from '../lib/urlstate';

  // §24: every stock item in the workspace, searchable by part, IPN, MPN, serial or lot, and
  // filterable by location and status. Live (STK-13).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let locations = $state<Location[]>([]);
  let items = $state<ItemView[] | null>(null);
  let error = $state('');
  let noAccess = $state(false);

  // svelte-ignore state_referenced_locally
  const live = new InventoryLive(id);
  // svelte-ignore state_referenced_locally
  const api = inventory(id);
  onDestroy(() => live.close());

  const q = $derived(router.param('q') ?? '');
  const location = $derived(router.param('location') ?? '');
  const status = $derived(router.param('status') ?? '');
  const sort = $derived(router.param('sort') ?? '');

  async function loadMeta() {
    try {
      [ws, locations] = await Promise.all([workspaces.get(id), api.locations().then((l) => l.locations.map((x) => x.location))]);
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  let seq = 0;
  async function load() {
    const mine = ++seq;
    try {
      const r = await api.stock({ q: q.trim(), location, status, sort });
      if (mine === seq) items = r;
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  loadMeta();
  $effect(() => {
    void [q, location, status, sort];
    const t = setTimeout(load, q ? 150 : 0);
    return () => clearTimeout(t);
  });
  const off = live.on({ stock: () => load(), locations: () => loadMeta() });
  onDestroy(off);
  const options = $derived(locationOptions(locations, true));
  let scanMove = $state(false);
  let adding = $state(false);
  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));
</script>

{#if noAccess}
  <section class="stack"><PageHeader title="No access" /><p>You’re not a member of this workspace, or it doesn’t exist.</p></section>
{:else}
  <section class="stack">
    <PageHeader title="Stock">
      {#snippet meta()}
        {#if live.status !== 'online'}<span class="tag tag-warn">{live.status === 'connecting' ? 'Connecting…' : 'Offline: inventory needs a connection'}</span>{/if}
      {/snippet}
      {#snippet actions()}
        <a class="button" href={inventory(id).stockCsvUrl({ location, status, q: q.trim() })} download="stock-on-hand.csv">{q || location || status ? 'Export these' : 'Export CSV'}</a>
        {#if canEdit}
          <button class="button" onclick={() => (scanMove = true)}>Scan to move</button>
          <div class="phone-bar"><button class="button primary" onclick={() => (adding = true)}>Add stock</button></div>
        {/if}
      {/snippet}
    </PageHeader>
    <InvNav workspaceId={id} current="stock" />
    <ScanMove bind:open={scanMove} />
    <AddStockFlow bind:open={adding} workspaceId={id} onadded={load} />

    <div class="row wrap">
      <input class="grow" type="search" aria-label="Search stock" placeholder="Part, part number, serial, lot…" value={q} oninput={(e) => setParam('q', (e.currentTarget as HTMLInputElement).value || null)} />
      <select aria-label="Location" value={location} onchange={(e) => setParam('location', (e.currentTarget as HTMLSelectElement).value || null)}>
        <option value="">Everywhere</option>
        {#each options as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
      </select>
      <select aria-label="Status" value={status} onchange={(e) => setParam('status', (e.currentTarget as HTMLSelectElement).value || null)}>
        <option value="">In stock or installed</option>
        <option value="ok">OK</option>
        <option value="damaged">Damaged</option>
        <option value="installed">Installed</option>
        <option value="consumed">Used up</option>
        <option value="scrapped">Scrapped</option>
        <option value="all">Everything</option>
      </select>
      <select class="sort-select" aria-label="Sort stock" value={sort || 'mine'} onchange={(e) => setParam('sort', (e.currentTarget as HTMLSelectElement).value === 'mine' ? null : (e.currentTarget as HTMLSelectElement).value)}>
        {#each STOCK_SORTS as s (s.value)}<option value={s.value}>{s.label}</option>{/each}
      </select>
    </div>

    {#if items === null}
      <LoadState {error} onretry={load} />
    {:else if items.length === 0}
      <div class="card empty stack">
        {#if q || location || status}
          <p class="muted">Nothing matches.</p>
        {:else}
          <p class="muted">No stock yet.</p>
          {#if canEdit}<div class="row"><button class="button primary" onclick={() => (adding = true)}>Add stock</button></div>{/if}
        {/if}
      </div>
    {:else}
      <ul class="items card" aria-label="Stock items">
        {#each items as v (v.item.id)}
          <li>
            <a class="item" href={`/w/${id}/stock/${v.item.id}`} onclick={navigate}>
              <span class="item-text">
                <span class="item-title-line">
                  <span class="item-name">{v.part?.name ?? 'Unknown part'}</span>
                  {#if v.item.serial || v.item.lot}<span class="mono">{v.item.serial ?? v.item.lot}</span>{/if}
                  {#if v.item.status !== 'ok'}<span class="tag" class:tag-warn={v.item.status === 'damaged'}>{STATUS_LABEL[v.item.status]}</span>{/if}
                </span>
                <span class="item-meta"><span class="mono">{v.ipn}</span>{' · '}{v.item.qty}{v.unit && v.unit !== 'ea' ? ` ${v.unit}` : ''}{#if v.location}{' · '}{v.location.join(' › ')}{/if}</span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
      {#if items.length >= 500}<p class="small muted">Showing the first 500. Search or filter to narrow it down.</p>{/if}
    {/if}
  </section>
{/if}
