<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import { library, PROC_SORTS, type Listing } from '../lib/api';
  import ItemList from '../lib/components/ItemList.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import { router } from '../lib/router.svelte';
  import { flag, setFlag, setParam } from '../lib/urlstate';

  // SHR-07: everything shared directly with me, my email or my org.
  let listing = $state<Listing | null>(null);
  let error = $state('');
  const showInactive = $derived(flag('inactive'));
  const sort = $derived(router.param('sort') ?? '');

  function load() {
    error = '';
    library
      .shared(showInactive, sort)
      .then((l) => {
        listing = l;
        error = '';
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  }

  $effect(() => {
    void [showInactive, sort];
    savedFirst(load);
  });
</script>

<section class="stack">
  <PageHeader title="Shared with me">
    {#snippet actions()}
      <Menu items={[{ label: 'Show inactive', current: showInactive, onselect: () => setFlag('inactive', !showInactive) }]} />
    {/snippet}
  </PageHeader>
  <div class="row wrap toolbar">
    <span class="grow"></span>
    <SortSelect options={PROC_SORTS} label="Sort procedures" value={sort} onchange={(v) => setParam('sort', v)} />
  </div>
  {#if listing}
    <ItemList procedures={listing.procedures} empty="Nothing has been shared with you yet. When someone shares a procedure with you, it appears here." />
  {:else}
    <LoadState {error} onretry={load} />
  {/if}
</section>
