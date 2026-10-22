<script lang="ts">
  import { isNoAccess, library, type FolderDetail } from '../lib/api';
  import Breadcrumb from '../lib/components/Breadcrumb.svelte';
  import ItemList from '../lib/components/ItemList.svelte';
  import MoveDialog from '../lib/components/MoveDialog.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import NoAccess from '../lib/components/NoAccess.svelte';
  import ShareDialog from '../lib/components/ShareDialog.svelte';
  import { router } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';

  let { id }: { id: string } = $props();

  let folder = $state<FolderDetail | null>(null);
  let noAccess = $state(false);
  let error = $state('');
  let showInactive = $state(false);
  let dialogs = $state({ share: false, move: false, rename: false, newProcedure: false, newFolder: false });

  const canEdit = $derived(folder !== null && folder.role !== 'viewer');

  async function load() {
    try {
      folder = await library.folder(id, showInactive);
      noAccess = false;
      error = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void id;
    void showInactive;
    load();
  });

  async function toggleInactive() {
    if (!folder) return;
    const next = !folder.inactive;
    const msg = next
      ? `Mark "${folder.name}" inactive? It will be hidden from lists, but nothing is deleted and you can reactivate it.`
      : `Reactivate "${folder.name}"?`;
    if (!confirm(msg)) return;
    await library.update('folder', id, { inactive: next });
    await load();
  }
</script>

{#if noAccess}
  <NoAccess kind="folder" {id} />
{:else if error}
  <p class="card error" role="alert">{error}</p>
{:else if folder}
  <section class="stack">
    <Breadcrumb crumbs={folder.breadcrumb} ownedByMe={folder.owner_id === session.me?.id} />
    <div class="row wrap">
      <h1 class="grow">📁 {folder.name}</h1>
      {#if folder.inactive}<span class="tag">Inactive</span>{/if}
    </div>
    <p class="muted small">Owner: {folder.owner_name} · Your access: {folder.role}</p>

    {#if canEdit}
      <div class="row wrap toolbar">
        <button class="button primary" onclick={() => (dialogs.newProcedure = true)}>New procedure</button>
        <button class="button" onclick={() => (dialogs.newFolder = true)}>New folder</button>
        <button class="button" onclick={() => (dialogs.share = true)}>Share</button>
        <button class="button" onclick={() => (dialogs.move = true)}>Move</button>
        <button class="button" onclick={() => (dialogs.rename = true)}>Rename</button>
        <button class="button" onclick={toggleInactive}>{folder.inactive ? 'Reactivate' : 'Mark inactive'}</button>
      </div>
    {/if}

    <label class="row small">
      <input type="checkbox" bind:checked={showInactive} />
      Show inactive
    </label>

    <ItemList folders={folder.folders} procedures={folder.procedures} empty="This folder is empty." />
  </section>

  <ShareDialog bind:open={dialogs.share} kind="folder" {id} name={folder.name} />
  <MoveDialog bind:open={dialogs.move} kind="folder" {id} name={folder.name} isOwner={folder.owner_id === session.me?.id} onmoved={load} />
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
  <NameDialog
    bind:open={dialogs.newProcedure}
    title="New procedure"
    label="Title"
    submitLabel="Create"
    onsubmit={async (title) => {
      const created = await library.createProcedure(title, id);
      router.go(`/p/${created.id}`);
    }}
  />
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
  <p class="muted">Loading…</p>
{/if}
