<script lang="ts">
  import { library, type Listing } from '../lib/api';
  import ImportDialog from '../lib/components/ImportDialog.svelte';
  import ItemList from '../lib/components/ItemList.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import RunList from '../lib/components/RunList.svelte';
  import SearchBox from '../lib/components/SearchBox.svelte';
  import { runsApi, type RunSummary } from '../lib/run/api';
  import { router } from '../lib/router.svelte';
  import { feedback } from '../lib/ui/feedback.svelte';

  // SHR-05: My Procedures — items I own at my root. RUN-04: runs assigned to me.
  let listing = $state<Listing | null>(null);
  let assigned = $state<RunSummary[]>([]);
  let showInactive = $state(false);
  let newProcedure = $state(false);
  let newFolder = $state(false);
  let importing = $state(false);

  async function load() {
    listing = (await feedback.attempt(() => library.root(showInactive))) ?? listing;
  }

  $effect(() => {
    void showInactive;
    load();
  });
  runsApi
    .assigned()
    .then((r) => (assigned = r))
    .catch(() => {});
</script>

<section class="stack">
  <PageHeader title="My Procedures">
    {#snippet actions()}
      <button class="button primary" onclick={() => (newProcedure = true)}>New procedure</button>
      <!-- Same order and place as in a folder: one main action, the rest under ⋯ -->
      <Menu
        items={[
          { label: 'New folder', onselect: () => (newFolder = true) },
          { label: 'Import procedure…', onselect: () => (importing = true) },
        ]}
      />
    {/snippet}
  </PageHeader>

  <SearchBox />

  {#if assigned.length}
    <h2>Assigned to me</h2>
    <RunList runs={assigned} showProcedure />
  {/if}

  <div class="row wrap">
    <h2 class="grow">Procedures and folders</h2>
    <label class="row small"><input type="checkbox" bind:checked={showInactive} /> Show inactive</label>
  </div>
  {#if listing}
    <ItemList folders={listing.folders} procedures={listing.procedures} empty="No procedures yet. Create one to get started." />
  {:else}
    <p class="muted">Loading…</p>
  {/if}
</section>

<ImportDialog bind:open={importing} />
<NameDialog
  bind:open={newProcedure}
  title="New procedure"
  label="Title"
  submitLabel="Create"
  onsubmit={async (title) => {
    const { id } = await library.createProcedure(title, null);
    router.go(`/p/${id}/rev/A`);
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
