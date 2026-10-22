<script lang="ts">
  import { library, type Listing } from '../lib/api';
  import ItemList from '../lib/components/ItemList.svelte';

  // SHR-07: everything shared directly with me, my email or my org.
  let listing = $state<Listing | null>(null);
  let error = $state('');
  let showInactive = $state(false);

  $effect(() => {
    library
      .shared(showInactive)
      .then((l) => {
        listing = l;
        error = '';
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });
</script>

<section class="stack">
  <h1>Shared with me</h1>
  <label class="row small">
    <input type="checkbox" bind:checked={showInactive} />
    Show inactive
  </label>
  {#if error}<p class="card error" role="alert">{error}</p>{/if}
  {#if listing}
    <ItemList folders={listing.folders} procedures={listing.procedures} empty="Nothing has been shared with you yet." />
  {:else if !error}
    <p class="muted">Loading…</p>
  {/if}
</section>
