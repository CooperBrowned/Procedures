<script lang="ts">
  import NewProcedureDialog from '../lib/components/NewProcedureDialog.svelte';
  import { isNoAccess, library, PROC_SORTS, type FolderDetail } from '../lib/api';
  import Breadcrumb from '../lib/components/Breadcrumb.svelte';
  import ImportDialog from '../lib/components/ImportDialog.svelte';
  import ItemList from '../lib/components/ItemList.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu, { type MenuItem } from '../lib/components/Menu.svelte';
  import MoveDialog from '../lib/components/MoveDialog.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import NoAccess from '../lib/components/NoAccess.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import ShareDialog from '../lib/components/ShareDialog.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import { router } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';
  import { confirmAction, feedback } from '../lib/ui/feedback.svelte';
  import { flag, setFlag, setParam } from '../lib/urlstate';

  let { id }: { id: string } = $props();

  let folder = $state<FolderDetail | null>(null);
  let noAccess = $state(false);
  const showInactive = $derived(flag('inactive'));
  const sort = $derived(router.param('sort') ?? '');
  let loadError = $state('');
  let dialogs = $state({ share: false, move: false, rename: false, newProcedure: false, newFolder: false, importing: false });

  const canEdit = $derived(folder !== null && folder.role !== 'viewer');
  const isOwner = $derived(folder?.owner_id === session.me?.id);

  async function load() {
    try {
      folder = await library.folder(id, showInactive, sort);
      noAccess = false;
      loadError = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else loadError = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void [id, showInactive, sort];
    load();
  });

  async function toggleInactive() {
    if (!folder) return;
    const next = !folder.inactive;
    const ok = await confirmAction({
      title: next ? `Mark "${folder.name}" inactive?` : `Reactivate "${folder.name}"?`,
      message: next ? 'It will be hidden from lists. Nothing is deleted and you can reactivate it any time.' : 'It will show in lists again.',
      confirmLabel: next ? 'Mark inactive' : 'Reactivate',
      danger: next,
    });
    if (ok && (await feedback.attempt(() => library.update('folder', id, { inactive: next })))) await load();
  }

  const menu = $derived.by((): MenuItem[] => [
    { label: 'New folder', hidden: !canEdit, onselect: () => (dialogs.newFolder = true) },
    { label: 'Import procedure…', hidden: !canEdit, onselect: () => (dialogs.importing = true) },
    { label: 'Share', hidden: !canEdit, onselect: () => (dialogs.share = true) },
    { label: 'Move', hidden: !canEdit, onselect: () => (dialogs.move = true) },
    { label: 'Rename', hidden: !canEdit, onselect: () => (dialogs.rename = true) },
    { label: folder?.inactive ? 'Reactivate' : 'Mark inactive', hidden: !canEdit, danger: !folder?.inactive, onselect: toggleInactive },
  ]);
</script>

{#if noAccess}
  <NoAccess kind="folder" {id} />
{:else if folder}
  <section class="stack">
    <PageHeader title={folder.name}>
      {#snippet crumbs()}<Breadcrumb crumbs={folder!.breadcrumb} workspace={folder!.workspace} />{/snippet}
      {#snippet status()}{#if folder!.inactive}<span class="tag">Inactive</span>{/if}{/snippet}
      {#snippet meta()}Folder · Owner: {folder!.owner_name} · Your access: {folder!.role}{/snippet}
      {#snippet actions()}
        {#if canEdit}<button class="button primary" onclick={() => (dialogs.newProcedure = true)}>New procedure</button>{/if}
        <Menu items={menu} />
      {/snippet}
    </PageHeader>

    <div class="row wrap">
      <h2 class="grow">Procedures and folders</h2>
      <SortSelect options={PROC_SORTS} label="Sort procedures" value={sort} onchange={(v) => setParam('sort', v)} />
      <label class="chip-toggle"><input type="checkbox" checked={showInactive} onchange={(e) => setFlag('inactive', (e.currentTarget as HTMLInputElement).checked)} /> Show inactive</label>
    </div>
    <ItemList folders={folder.folders} procedures={folder.procedures} empty="This folder is empty." />
  </section>

  <ShareDialog bind:open={dialogs.share} kind="folder" {id} name={folder.name} workspace={folder.workspace} />
  <ImportDialog bind:open={dialogs.importing} folderId={id} />
  <MoveDialog bind:open={dialogs.move} kind="folder" {id} name={folder.name} workspace={folder.workspace} current={folder.breadcrumb.at(-1) ?? null} onmoved={load} />
  <NameDialog
    bind:open={dialogs.rename}
    title="Rename folder"
    label="Name"
    initial={folder.name}
    onsubmit={async (name) => {
      await library.update('folder', id, { name });
      await load();
    }}
  />
  {#if folder.workspace}
    <NewProcedureDialog bind:open={dialogs.newProcedure} workspaceId={folder.workspace.id} folderId={id} />
  {:else}
    <NameDialog
      bind:open={dialogs.newProcedure}
      title="New procedure"
      label="Title"
      submitLabel="Create"
      onsubmit={async (title) => {
        const created = await library.createProcedure(title, id);
        router.go(`/p/${created.id}/rev/A`);
      }}
    />
  {/if}
  <NameDialog
    bind:open={dialogs.newFolder}
    title="New folder"
    label="Name"
    submitLabel="Create"
    onsubmit={async (name) => {
      await library.createFolder(name, id);
      await load();
    }}
  />
{:else}
  <LoadState error={loadError} onretry={load} />
{/if}
