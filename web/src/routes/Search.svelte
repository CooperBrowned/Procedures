<script lang="ts">
  import { library, type ListItem } from '../lib/api';
  import ItemList from '../lib/components/ItemList.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SearchBox from '../lib/components/SearchBox.svelte';
  import { itemName, searchInventory, type ItemView, type PartSummary } from '../lib/inventory/api';
  import { navigate, router } from '../lib/router.svelte';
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
  <PageHeader title="Search" />
  <div class="row search-row">
    <div class="grow"><SearchBox initial={q} live autofocus={!q} /></div>
    <button class="button" onclick={() => (scanning = true)} aria-label="Scan a label">Scan</button>
  </div>
  <ScanDialog bind:open={scanning} />
  <label class="chip-toggle">
    <input type="checkbox" checked={showInactive} onchange={(e) => setInactive((e.currentTarget as HTMLInputElement).checked)} />
    Show inactive
  </label>
  {#if error}<p class="card error" role="alert">{error}</p>{/if}
  {#if !q.trim()}
    <p class="muted">Type part of a procedure’s title, or a part’s name, IPN, MPN or SKU. Press <kbd>/</kbd> anywhere to come back here.</p>
  {:else if results}
    {#if inventoryHits.length}
      <h2>Procedures</h2>
    {/if}
    <ItemList procedures={results} empty={`No procedures match "${q}".`} />
    {#each inventoryHits as w (w.workspace.id)}
      {#if w.parts.length}
        <h2>Parts{many ? ` in ${w.workspace.name}` : ''}</h2>
        <ul class="list card">
          {#each w.parts as p (p.id)}
            <li><a href={`/w/${w.workspace.id}/parts/${p.id}`} onclick={navigate}><span class="mono small">{p.ipn}</span> {p.name}</a></li>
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
