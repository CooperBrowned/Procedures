<script lang="ts">
  import { library, type ListItem } from '../lib/api';
  import ItemList from '../lib/components/ItemList.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SearchBox from '../lib/components/SearchBox.svelte';
  import { router } from '../lib/router.svelte';

  // UI-07: title search across everything I can open; inactive only when asked.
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
  <SearchBox initial={q} live autofocus={!q} />
  <label class="chip-toggle">
    <input type="checkbox" checked={showInactive} onchange={(e) => setInactive((e.currentTarget as HTMLInputElement).checked)} />
    Show inactive
  </label>
  {#if error}<p class="card error" role="alert">{error}</p>{/if}
  {#if !q.trim()}
    <p class="muted">Type part of a procedure’s title. Press <kbd>/</kbd> anywhere to come back here.</p>
  {:else if results}
    <ItemList procedures={results} empty={`No procedures match "${q}".`} />
  {:else if !error}
    <p class="muted">Searching…</p>
  {/if}
</section>
