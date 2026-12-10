<script lang="ts">
  import { library, workspaces, type Crumb, type Kind, type ListItem, type WorkspaceSummary, type WsInfo } from '../api';
  import Dialog from './Dialog.svelte';

  // SHR-06, WS-10: pick a destination — a workspace's root or a folder. Moving to another
  // workspace takes a folder's contents along and needs editor rights in both.
  let {
    open = $bindable(false),
    kind,
    id,
    name,
    workspace = null,
    current = null,
    onmoved,
  }: { open: boolean; kind: Kind; id: string; name: string; workspace?: WsInfo | null; current?: Crumb | null; onmoved?: () => void } = $props();

  type Here = { type: 'top' } | { type: 'ws'; ws: WsInfo } | { type: 'folder'; id: string; name: string; canEdit: boolean; ws: WsInfo | null };

  let here = $state<Here>({ type: 'top' });
  let trail = $state<Crumb[]>([]);
  let spaces = $state<WorkspaceSummary[]>([]);
  let folders = $state<ListItem[]>([]);
  let sharedFolders = $state<ListItem[]>([]);
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (open) {
      if (workspace?.role) openWorkspace(workspace);
      else openTop();
    }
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

  const openTop = () =>
    guard(async () => {
      const [list, shared] = await Promise.all([workspaces.list(), library.shared()]);
      here = { type: 'top' };
      trail = [];
      spaces = list.filter((w) => !w.archived && w.role !== 'viewer');
      folders = [];
      sharedFolders = shared.folders.filter((f) => f.id !== id);
    });

  const openWorkspace = (ws: WsInfo) =>
    guard(async () => {
      const detail = await workspaces.get(ws.id);
      here = { type: 'ws', ws: detail };
      trail = [];
      folders = detail.folders.filter((f) => f.id !== id);
      sharedFolders = [];
    });

  const openFolder = (folderId: string) =>
    guard(async () => {
      const f = await library.folder(folderId);
      here = { type: 'folder', id: f.id, name: f.name, canEdit: f.role !== 'viewer', ws: f.workspace };
      trail = f.breadcrumb;
      folders = f.folders.filter((c) => c.id !== id);
      sharedFolders = [];
    });

  const wsLabel = (ws: WsInfo) => (ws.personal ? 'Personal' : ws.name);
  const hereWs = $derived(here.type === 'ws' ? here.ws : here.type === 'folder' ? here.ws : null);
  const isCurrent = $derived(
    here.type === 'folder' ? here.id === current?.id : here.type === 'ws' ? !current && here.ws.id === workspace?.id : false,
  );
  const crossing = $derived(!!hereWs && !!workspace && hereWs.id !== workspace.id);
  const canMoveHere = $derived(
    here.type === 'folder' ? here.canEdit : here.type === 'ws' ? !here.ws.archived && (here.ws.role === 'admin' || here.ws.role === 'editor') : false,
  );

  let newFolder = $state('');
  let naming = $state(false);

  const createHere = () =>
    guard(async () => {
      const folderName = newFolder.trim();
      if (!folderName || here.type === 'top') return;
      const { id: fid } =
        here.type === 'folder' ? await library.createFolder(folderName, here.id) : await library.createFolder(folderName, null, here.ws.id);
      naming = false;
      newFolder = '';
      await openFolder(fid);
    });

  const moveHere = () =>
    guard(async () => {
      if (here.type === 'folder') await library.move(kind, id, here.id);
      else if (here.type === 'ws') await library.move(kind, id, null, here.ws.id);
      else return;
      open = false;
      onmoved?.();
    });
</script>

<Dialog bind:open title={`Move "${name}"`}>
  <p class="muted small">
    Currently in {current ? current.name : workspace?.role ? wsLabel(workspace) : 'a shared folder'}. Choose where to move it.
  </p>
  <nav class="crumbs small" aria-label="Location">
    <button class="link" onclick={openTop}>All workspaces</button>
    {#if hereWs?.role}
      <span aria-hidden="true">›</span>
      {#if here.type === 'ws'}<strong>{wsLabel(hereWs)}</strong>{:else}<button class="link" onclick={() => openWorkspace(hereWs)}>{wsLabel(hereWs)}</button>{/if}
    {/if}
    {#each trail as c (c.id)}
      <span aria-hidden="true">›</span>
      <button class="link" onclick={() => openFolder(c.id)}>{c.name}</button>
    {/each}
    {#if here.type === 'folder'}<span aria-hidden="true">›</span><strong>{here.name}</strong>{/if}
  </nav>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <ul class="list picker">
    {#if here.type === 'top'}
      {#each spaces as w (w.id)}
        <li><button class="button wide" onclick={() => openWorkspace(w)}>🗂 {wsLabel(w)}</button></li>
      {/each}
    {/if}
    {#each folders as f (f.id)}
      <li><button class="button wide" onclick={() => openFolder(f.id)}>📁 {f.name}</button></li>
    {/each}
    {#if sharedFolders.length}
      <li class="muted small">Shared with me</li>
      {#each sharedFolders as f (f.id)}
        <li><button class="button wide" onclick={() => openFolder(f.id)}>📁 {f.name}</button></li>
      {/each}
    {/if}
    {#if here.type !== 'top' && folders.length === 0}
      <li class="muted small">No folders here.</li>
    {/if}
  </ul>

  {#if here.type !== 'top'}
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
    {:else if canMoveHere}
      <button type="button" class="button" onclick={() => (naming = true)}>+ New folder here</button>
    {/if}
  {/if}

  {#if crossing && !isCurrent}
    <p class="notice small">
      This moves it to another workspace{kind === 'folder' ? ', with everything inside it' : ''}. Members of {workspace ? wsLabel(workspace) : 'its workspace'} lose
      access unless it’s shared with them directly.
    </p>
  {/if}

  <div class="row wrap dialog-actions">
    <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
    {#if here.type === 'top'}
      <span class="muted small">Pick a workspace or folder.</span>
    {:else if isCurrent}
      <span class="muted small">It’s already here.</span>
    {:else}
      <button class="button primary" disabled={busy || !canMoveHere} onclick={moveHere}>
        Move to {here.type === 'folder' ? here.name : wsLabel(here.ws)}
      </button>
      {#if !canMoveHere}<span class="muted small">You can only view this.</span>{/if}
    {/if}
  </div>
</Dialog>
