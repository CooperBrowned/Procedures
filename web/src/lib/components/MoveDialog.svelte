<script lang="ts">
  import { library, type Crumb, type Kind, type ListItem } from '../api';
  import Dialog from './Dialog.svelte';

  // SHR-06: pick a destination folder. Only the item's owner can move it to their My Procedures.
  let {
    open = $bindable(false),
    kind,
    id,
    name,
    isOwner,
    current = null,
    onmoved,
  }: { open: boolean; kind: Kind; id: string; name: string; isOwner: boolean; current?: Crumb | null; onmoved?: () => void } = $props();


  let here = $state<{ id: string; name: string; canEdit: boolean } | null>(null);
  let trail = $state<Crumb[]>([]);
  let folders = $state<ListItem[]>([]);
  let sharedFolders = $state<ListItem[]>([]);
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (open) openRoot();
  });

  async function guard(task: () => Promise<void>) {
    error = '';
    busy = true;
    try {
      await task();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const openRoot = () =>
    guard(async () => {
      const [mine, shared] = await Promise.all([library.root(), library.shared()]);
      here = null;
      trail = [];
      folders = mine.folders.filter((f) => f.id !== id);
      sharedFolders = shared.folders.filter((f) => f.id !== id);
    });

  const openFolder = (folderId: string) =>
    guard(async () => {
      const f = await library.folder(folderId);
      here = { id: f.id, name: f.name, canEdit: f.role !== 'viewer' };
      trail = f.breadcrumb;
      folders = f.folders.filter((c) => c.id !== id);
      sharedFolders = [];
    });

  const isCurrent = $derived((here?.id ?? null) === (current?.id ?? null));
  let newFolder = $state('');
  let naming = $state(false);

  const createHere = () =>
    guard(async () => {
      const name = newFolder.trim();
      if (!name) return;
      const { id: fid } = await library.createFolder(name, here?.id ?? null);
      naming = false;
      newFolder = '';
      await openFolder(fid);
    });

  const moveHere = () =>
    guard(async () => {
      await library.move(kind, id, here?.id ?? null);
      open = false;
      onmoved?.();
    });
</script>

<Dialog bind:open title={`Move "${name}"`}>
  <p class="muted small">Currently in {current ? current.name : 'My Procedures'}. Choose where to move it.</p>
  <nav class="crumbs small" aria-label="Location">
    <button class="link" onclick={openRoot}>My Procedures</button>
    {#each trail as c (c.id)}
      <span aria-hidden="true">›</span>
      <button class="link" onclick={() => openFolder(c.id)}>{c.name}</button>
    {/each}
    {#if here}<span aria-hidden="true">›</span><strong>{here.name}</strong>{/if}
  </nav>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <ul class="list picker">
    {#each folders as f (f.id)}
      <li><button class="button wide" onclick={() => openFolder(f.id)}>📁 {f.name}</button></li>
    {/each}
    {#if sharedFolders.length}
      <li class="muted small">Shared with me</li>
      {#each sharedFolders as f (f.id)}
        <li><button class="button wide" onclick={() => openFolder(f.id)}>📁 {f.name}</button></li>
      {/each}
    {/if}
    {#if folders.length === 0 && sharedFolders.length === 0}
      <li class="muted small">No folders here.</li>
    {/if}
  </ul>

  {#if naming}
    <form
      class="row"
      onsubmit={(e) => {
        e.preventDefault();
        createHere();
      }}
    >
      <label class="grow"><span class="sr-only">New folder name</span><input bind:value={newFolder} maxlength="200" placeholder="New folder name" /></label>
      <button type="button" class="button" onclick={() => (naming = false)}>Cancel</button>
      <button class="button" disabled={busy || !newFolder.trim()}>Create</button>
    </form>
  {:else if !here || here.canEdit}
    <button type="button" class="button" onclick={() => (naming = true)}>+ New folder here</button>
  {/if}

  <div class="row wrap dialog-actions">
    <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
    {#if isCurrent}
      <span class="muted small">It’s already here.</span>
    {:else if here}
      <button class="button primary" disabled={busy || !here.canEdit} onclick={moveHere}>Move to {here.name}</button>
      {#if !here.canEdit}<span class="muted small">You can only view this folder.</span>{/if}
    {:else}
      <button class="button primary" disabled={busy || !isOwner} onclick={moveHere}>Move to My Procedures</button>
      {#if !isOwner}<span class="muted small">Only the owner can move this to their My Procedures.</span>{/if}
    {/if}
  </div>
</Dialog>
