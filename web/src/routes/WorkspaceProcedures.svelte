<script lang="ts">
  import NewProcedureDialog from '../lib/components/NewProcedureDialog.svelte';
  import { isNoAccess, library, PROC_SORTS, workspaces, type WorkspaceDetail } from '../lib/api';
  import ImportDialog from '../lib/components/ImportDialog.svelte';
  import ItemList from '../lib/components/ItemList.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import ProceduresSwitch from '../lib/nav/ProceduresSwitch.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { flag, setFlag, setParam } from '../lib/urlstate';

  // The Procedures tab (docs/ui-flows/navigation.md §3): the workspace's folders and procedures.
  // Its members see everything in it at their workspace role (WS-04).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let error = $state('');
  let noAccess = $state(false);
  const showInactive = $derived(flag('inactive'));
  const sort = $derived(router.param('sort') ?? '');
  const dialogs = $state({ procedure: false, folder: false, import: false });

  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));

  async function load() {
    try {
      ws = await workspaces.get(id, showInactive, sort);
      error = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void [showInactive, sort];
    load();
  });

</script>

{#if noAccess}
  <section class="stack">
    <PageHeader title="No access" />
    <p>You’re not a member of this workspace, or it doesn’t exist. Ask one of its admins to add you or send you an invite link.</p>
    <p><a href="/w" onclick={navigate}>Your workspaces</a></p>
  </section>
{:else if ws}
  <section class="stack">
    <PageHeader title="Procedures">
      {#snippet status()}
        {#if ws!.archived}<span class="tag">Archived</span>{/if}
      {/snippet}
      {#snippet actions()}
        {#if canEdit}<button class="button primary" onclick={() => (dialogs.procedure = true)}>New procedure</button>{/if}
        <Menu
          items={[
            { label: 'New folder', onselect: () => (dialogs.folder = true), hidden: !canEdit },
            { label: 'Import procedure…', onselect: () => (dialogs.import = true), hidden: !canEdit },
          ]}
        />
      {/snippet}
    </PageHeader>
    <ProceduresSwitch workspaceId={id} current="procedures" />

    {#if ws.archived}
      <p class="notice small">This workspace is archived, so everything in it is read-only.</p>
    {/if}

    <div class="row wrap">
      <span class="grow"></span>
      <SortSelect options={PROC_SORTS} label="Sort procedures" value={sort} onchange={(v) => setParam('sort', v)} />
      <label class="chip-toggle"><input type="checkbox" checked={showInactive} onchange={(e) => setFlag('inactive', (e.currentTarget as HTMLInputElement).checked)} /> Show inactive</label>
    </div>
    <ItemList folders={ws.folders} procedures={ws.procedures} empty={canEdit ? 'Nothing here yet. Create a procedure or folder to get started.' : 'Nothing here yet.'} />
  </section>

  <ImportDialog bind:open={dialogs.import} workspaceId={id} />
  <NewProcedureDialog bind:open={dialogs.procedure} workspaceId={id} folderId={null} />
  <NameDialog
    bind:open={dialogs.folder}
    title="New folder"
    label="Name"
    submitLabel="Create"
    onsubmit={async (name) => {
      await library.createFolder(name, null, id);
      await load();
    }}
  />
{:else}
  <LoadState {error} onretry={load} />
{/if}
