<script lang="ts">
  import { library, type Listing } from '../lib/api';
  import ItemList from '../lib/components/ItemList.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import SearchBox from '../lib/components/SearchBox.svelte';
  import { router } from '../lib/router.svelte';

  // SHR-05: My Procedures — items I own at my root.
  let listing = $state<Listing | null>(null);
  let error = $state('');
  let showInactive = $state(false);
  let newProcedure = $state(false);
  let newFolder = $state(false);

  async function load() {
    try {
      listing = await library.root(showInactive);
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void showInactive;
    load();
  });
</script>

<section class="stack">
  <div class="row wrap">
    <h1 class="grow">My Procedures</h1>
    <button class="button primary" onclick={() => (newProcedure = true)}>New procedure</button>
    <button class="button" onclick={() => (newFolder = true)}>New folder</button>
  </div>

  <SearchBox />

  <label class="row small">
    <input type="checkbox" bind:checked={showInactive} />
    Show inactive
  </label>

  {#if error}<p class="card error" role="alert">{error}</p>{/if}
  {#if listing}
    <ItemList folders={listing.folders} procedures={listing.procedures} empty="No procedures yet. Create one to get started." />
  {:else if !error}
    <p class="muted">Loading…</p>
  {/if}
</section>

<NameDialog
  bind:open={newProcedure}
  title="New procedure"
  label="Title"
  submitLabel="Create"
  onsubmit={async (title) => {
    const { id } = await library.createProcedure(title, null);
    router.go(`/p/${id}`);
  }}
/>
<NameDialog
  bind:open={newFolder}
  title="New folder"
  label="Name"
  submitLabel="Create"
  onsubmit={async (name) => {
    await library.createFolder(name, null);
    await load();
  }}
/>
