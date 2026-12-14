<script lang="ts">
  import { library, type ListItem } from '../lib/api';
  import ItemList from '../lib/components/ItemList.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SearchBox from '../lib/components/SearchBox.svelte';
  import { itemName, partCode, searchInventory, type ItemView, type PartSummary } from '../lib/inventory/api';
  import { navigate, router } from '../lib/router.svelte';
  import RunList from '../lib/components/RunList.svelte';
  import { connection } from '../lib/connection.svelte';
  import { runsApi, type RunSummary } from '../lib/run/api';
  import ScanDialog from '../lib/scan/ScanDialog.svelte';

  // UI-07, LBL-05: procedures by title, and parts and stock in each of my workspaces by name,
  // any IPN, bare number, MPN, SKU or parameter. Inactive procedures only when asked.
  const q = $derived(router.param('q') ?? '');
  // Kept in the URL, so Back returns to the same results.
  const showInactive = $derived(router.param('inactive') === '1');
  let results = $state<ListItem[] | null>(null);
  let error = $state('');

  function setInactive(on: boolean) {
    const params = new URLSearchParams(location.search);
    if (on) params.set('inactive', '1');
    else params.delete('inactive');
    router.go(`/search?${params}`, { replace: true });
  }

  let inventoryHits = $state<{ workspace: { id: string; name: string }; parts: PartSummary[]; items: ItemView[] }[]>([]);
  let scanning = $state(false);
  $effect(() => {
    const term = q.trim();
    inventoryHits = [];
    if (!term || !navigator.onLine) return;
    searchInventory(term)
      .then((r) => {
        if (q.trim() === term) inventoryHits = r;
      })
      .catch(() => {});
  });
  const many = $derived(inventoryHits.length > 1);

  let runHits = $state<RunSummary[]>([]);
  $effect(() => {
    const term = q.trim();
    runHits = [];
    if (!term || !connection.online) return;
    runsApi
      .search(term)
      .then((r) => {
        if (q.trim() === term) runHits = r;
      })
      .catch(() => {});
  });

  $effect(() => {
    const term = q;
    const inactive = showInactive;
    if (!term.trim()) {
      results = [];
      return;
    }
    library
      .search(term, inactive)
      .then((r) => {
        results = r;
        error = '';
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });
</script>

<section class="stack">
  <PageHeader title="Search">
    {#snippet actions()}
      <Menu items={[{ label: 'Show inactive', current: showInactive, onselect: () => setInactive(!showInactive) }]} />
    {/snippet}
  </PageHeader>
  <div class="row search-row">
    <div class="grow"><SearchBox initial={q} live autofocus={!q} /></div>
    <button class="button" onclick={() => (scanning = true)} aria-label="Scan a label">Scan</button>
  </div>
  <ScanDialog bind:open={scanning} />
  {#if error}<p class="card error" role="alert">{error}</p>{/if}
  {#if !q.trim()}
    <p class="muted">Type part of a procedure’s title, a run’s name or number, or a part’s name, IPN, MPN or SKU. Press <kbd>/</kbd> anywhere to come back here.</p>
  {:else if results}
    {#if !connection.online}
      <p class="notice small">You’re offline, so only procedures saved on this device are searched. Runs, parts and stock need a connection.</p>
    {/if}
    {#if inventoryHits.length || runHits.length}
      <h2>Procedures</h2>
    {/if}
    <ItemList procedures={results} empty={`No procedures match "${q}".`} />
    {#if runHits.length}
      <h2>Runs</h2>
      <RunList runs={runHits} showProcedure />
    {/if}
    {#each inventoryHits as w (w.workspace.id)}
      {#if w.parts.length}
        <h2>Parts{many ? ` in ${w.workspace.name}` : ''}</h2>
        <ul class="list card">
          {#each w.parts as p (p.id)}
            <li><a href={`/w/${w.workspace.id}/parts/${p.id}`} onclick={navigate}><span class="mono small">{partCode(p)}</span> {p.name}</a></li>
          {/each}
        </ul>
      {/if}
      {#if w.items.length}
        <h2>Stock{many ? ` in ${w.workspace.name}` : ''}</h2>
        <ul class="list card">
          {#each w.items as v (v.item.id)}
            <li>
              <a href={`/w/${w.workspace.id}/stock/${v.item.id}`} onclick={navigate}>{itemName(v)}</a>
              <div class="small muted">{v.item.qty} {v.unit ?? ''} · {v.location?.join(' › ') ?? v.item.status}</div>
            </li>
          {/each}
        </ul>
      {/if}
    {/each}
  {:else if !error}
    <p class="muted">Searching…</p>
  {/if}
</section>
