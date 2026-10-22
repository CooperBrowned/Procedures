<script lang="ts">
  import { library, type ListItem } from '../lib/api';
  import ItemList from '../lib/components/ItemList.svelte';
  import SearchBox from '../lib/components/SearchBox.svelte';
  import { router } from '../lib/router.svelte';

  // UI-07: title search across everything I can open; inactive only when asked.
  const q = $derived(router.param('q') ?? '');
  let results = $state<ListItem[] | null>(null);
  let error = $state('');
  let showInactive = $state(false);

  $effect(() => {
    const term = q;
    const inactive = showInactive;
    results = null;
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
  <h1>Search</h1>
  <SearchBox initial={q} />
  <label class="row small">
    <input type="checkbox" bind:checked={showInactive} />
    Show inactive
  </label>
  {#if error}<p class="card error" role="alert">{error}</p>{/if}
  {#if results}
    <ItemList procedures={results} empty={`No procedures match "${q}".`} />
  {:else if !error}
    <p class="muted">Searching…</p>
  {/if}
</section>
