<script lang="ts">
  import { library, workspaces, type Listing } from '../lib/api';
  import ImportDialog from '../lib/components/ImportDialog.svelte';
  import ItemList from '../lib/components/ItemList.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import RunList from '../lib/components/RunList.svelte';
  import SearchBox from '../lib/components/SearchBox.svelte';
  import { recentItems } from '../lib/offline/cache';
  import { runsApi, type RunSummary } from '../lib/run/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import { router } from '../lib/router.svelte';
  import { flag, setFlag } from '../lib/urlstate';

  // WS-03: the personal workspace (formerly My Procedures, SHR-05). RUN-04: runs assigned to me.
  let listing = $state<Listing | null>(null);
  let assigned = $state<RunSummary[]>([]);
  // Open runs this device worked on recently, so getting back to one is a single tap.
  let recentRuns = $state<RunSummary[]>([]);
  recentItems<RunSummary>(8)
    .then((r) => (recentRuns = r.runs.filter((x) => x.state === 'open' && !x.inactive).slice(0, 5)))
    .catch(() => {});
  const continueRuns = $derived(recentRuns.filter((r) => !assigned.some((a) => a.id === r.id)));
  const showInactive = $derived(flag('inactive'));
  let loadError = $state('');
  let newProcedure = $state(false);
  let newFolder = $state(false);
  let importing = $state(false);

  async function load() {
    try {
      listing = await library.root(showInactive);
      loadError = '';
    } catch (e) {
      loadError = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void showInactive;
    load();
  });
  // WS-03: the personal workspace has its own parts too.
  let personalId = $state<string | null>(null);
  workspaces
    .list()
    .then((l) => (personalId = l.find((w) => w.personal)?.id ?? null))
    .catch(() => {});
  runsApi
    .assigned()
    .then((r) => (assigned = r))
    .catch(() => {});
</script>

<section class="stack">
  <PageHeader title="Personal">
    {#snippet actions()}
      <button class="button primary" onclick={() => (newProcedure = true)}>New procedure</button>
      <!-- Same order and place as in a folder: one main action, the rest under ⋯ -->
      <Menu
        items={[
          { label: 'New folder', onselect: () => (newFolder = true) },
          { label: 'Import procedure…', onselect: () => (importing = true) },
          { label: 'Parts', onselect: () => router.go(`/w/${personalId}/parts`), hidden: !personalId },
        ]}
      />
    {/snippet}
  </PageHeader>

  <SearchBox />

  {#if continueRuns.length}
    <h2>Continue where you left off</h2>
    <RunList runs={continueRuns} showProcedure />
  {/if}

  {#if assigned.length}
    <h2>Assigned to me</h2>
    <RunList runs={assigned} showProcedure />
  {/if}

  <div class="row wrap">
    <h2 class="grow">Procedures and folders</h2>
    <label class="chip-toggle"><input type="checkbox" checked={showInactive} onchange={(e) => setFlag('inactive', (e.currentTarget as HTMLInputElement).checked)} /> Show inactive</label>
  </div>
  {#if listing}
    <ItemList folders={listing.folders} procedures={listing.procedures} empty="No procedures yet. Create one to get started." />
  {:else}
    <LoadState error={loadError} onretry={load} />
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
