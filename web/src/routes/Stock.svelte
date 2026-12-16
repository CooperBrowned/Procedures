<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import { onDestroy } from 'svelte';
  import { isNoAccess, workspaces, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import AddStockFlow from '../lib/inventory/AddStockFlow.svelte';
  import ScanMove from '../lib/scan/ScanMove.svelte';
  import { amountText, inventory, locationOptions, runoutShort, STOCK_SORTS, type Location, type StockGroup } from '../lib/inventory/api';
  import InvNav from '../lib/inventory/InvNav.svelte';
  import FiltersMenu from '../lib/components/FiltersMenu.svelte';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { setParam } from '../lib/urlstate';

  // §24: the workspace's stock, one row per part revision with its total and when it runs out
  // (STK-16), searchable by part, IPN, MPN, serial or lot, and filterable by location and status.
  // A row with several items opens the list of its serials or lots. Live (STK-13).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let locations = $state<Location[]>([]);
  let items = $state<StockGroup[] | null>(null);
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
      const r = await api.stockGroups({ q: q.trim(), location, status, sort });
      if (mine === seq) items = r;
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  savedFirst(loadMeta);
  $effect(() => {
    void [q, location, status, sort];
    const t = setTimeout(() => savedFirst(load), q ? 150 : 0);
    return () => clearTimeout(t);
  });
  const off = live.on({ stock: () => load(), locations: () => loadMeta() });
  onDestroy(off);
  const options = $derived(locationOptions(locations, true));
  let scanMove = $state(false);
  let adding = $state(false);
  // A row of one item opens it; several open the part revision's list, with the same filters.
  function href(g: StockGroup) {
    if (g.item_id) return `/w/${id}/stock/${g.item_id}`;
    const p = new URLSearchParams(Object.entries({ rev: g.revision_id ?? '', location, status, q: q.trim() }).filter(([, v]) => v));
    const s = p.toString();
    return `/w/${id}/stock/part/${g.part?.id}${s ? `?${s}` : ''}`;
  }
  // Serials or lots: one names itself; several lead with how many ("4 lots: LT1, …").
  function count(g: StockGroup) {
    const n = g.codes.length + g.more_codes;
    return n > 1 ? `${n} ${g.tracking === 'serial' ? 'serials' : 'lots'}` : '';
  }
  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));
  function exportCsv() {
    const a = document.createElement('a');
    a.href = inventory(id).stockCsvUrl({ location, status, q: q.trim() });
    a.download = 'stock-on-hand.csv';
    document.body.appendChild(a);
    a.click();
    a.remove();
  }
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
        {#if canEdit}<div class="phone-bar"><button class="button primary" onclick={() => (adding = true)}>Add stock</button></div>{/if}
        <Menu
          items={[
            { label: 'Scan to move', onselect: () => (scanMove = true), hidden: !canEdit },
            { label: q || location || status ? 'Export these as CSV' : 'Export as CSV', onselect: exportCsv },
          ]}
        />
      {/snippet}
    </PageHeader>
    <InvNav workspaceId={id} current="stock" />
    <ScanMove bind:open={scanMove} />
    <AddStockFlow bind:open={adding} workspaceId={id} onadded={load} />

    <div class="row wrap toolbar">
      <input class="grow" type="search" aria-label="Search stock" placeholder="Part, part number, serial, lot…" value={q} oninput={(e) => setParam('q', (e.currentTarget as HTMLInputElement).value || null)} />
      <FiltersMenu count={(location ? 1 : 0) + (status ? 1 : 0)}>
        <label>
          Location
          <select value={location} onchange={(e) => setParam('location', (e.currentTarget as HTMLSelectElement).value || null)}>
            <option value="">Everywhere</option>
            {#each options as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
          </select>
        </label>
        <label>
          Status
          <select value={status} onchange={(e) => setParam('status', (e.currentTarget as HTMLSelectElement).value || null)}>
            <option value="">In stock or installed</option>
            <option value="ok">OK</option>
            <option value="damaged">Damaged</option>
            <option value="installed">Installed</option>
            <option value="consumed">Used up</option>
            <option value="scrapped">Scrapped</option>
            <option value="all">Everything</option>
          </select>
        </label>
      </FiltersMenu>
      <SortSelect options={STOCK_SORTS} label="Sort stock" value={sort} onchange={(v) => setParam('sort', v)} />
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
      <ul class="items card" aria-label="Stock">
        {#each items as g (`${g.part?.id}:${g.revision_id}`)}
          <li>
            <a class="item" href={href(g)} onclick={navigate}>
              <span class="item-text">
                <span class="item-title-line">
                  <span class="item-name">{g.part?.name ?? 'Unknown part'}</span>
                  {#if g.letter}<span class="tag">Rev {g.letter}</span>{/if}
                  {#if g.damaged}<span class="tag tag-warn">{g.items > 1 ? `${g.damaged} damaged` : 'Damaged'}</span>{/if}
                  {#if g.installed}<span class="tag">{g.items > 1 ? `${g.installed} installed` : 'Installed'}</span>{/if}
                </span>
                <span class="item-meta">
                  <span class="mono">{g.ipn}</span>{' · '}<strong>{g.part?.shape ? `${g.total} piece${g.total === '1' ? '' : 's'}` : amountText(g.total, g.unit, g.part)}</strong>
                  {#if g.codes.length}{' · '}{#if count(g)}{`${count(g)}: `}{/if}<span class="mono">{g.codes.join(', ')}{g.more_codes ? '…' : ''}</span>{/if}
                  {#if g.location}{' · '}{g.location.join(' › ')}{:else if g.places > 1}{' · '}{g.places} places{/if}
                  {#if runoutShort(g.runout)}{' · '}<span class="runout">{runoutShort(g.runout)}</span>{/if}
                </span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
      {#if items.length >= 500}<p class="small muted">Showing the first 500. Search or filter to narrow it down.</p>{/if}
    {/if}
  </section>
{/if}
