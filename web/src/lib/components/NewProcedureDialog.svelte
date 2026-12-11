<script lang="ts">
  import { library, workspaces, type ListItem } from '../api';
  import { router } from '../router.svelte';
  import Dialog from './Dialog.svelte';

  // create-procedure.md: Title, where it goes ("In: Rockets › Avionics", changeable), and an
  // optional description. It goes into the folder being looked at, else the last folder a procedure
  // was created into on this device, else the workspace's top level.
  let {
    open = $bindable(false),
    workspaceId,
    folderId,
    initialTitle = '',
    destination = (pid: string) => `/p/${pid}/rev/A`,
  }: {
    open: boolean;
    workspaceId: string;
    /** The folder on screen (null = the workspace's top level); undefined = use the remembered one. */
    folderId?: string | null;
    initialTitle?: string;
    destination?: (procedureId: string) => string;
  } = $props();

  const KEY = $derived(`procedures.newProcedureFolder:${workspaceId}`);

  let title = $state('');
  let description = $state('');
  let error = $state('');
  let busy = $state(false);
  // Where it will go, and the folder browser for changing it.
  let place = $state<string | null>(null);
  let crumbs = $state<{ id: string | null; name: string }[]>([]);
  let subfolders = $state<ListItem[]>([]);
  let choosing = $state(false);

  async function go(id: string | null) {
    try {
      if (id === null) {
        const w = await workspaces.get(workspaceId);
        crumbs = [{ id: null, name: w.personal ? 'Personal' : w.name }];
        subfolders = w.folders;
      } else {
        const f = await library.folder(id);
        if (f.workspace?.id !== workspaceId) return go(null);
        const root = (await workspaces.get(workspaceId)).name;
        crumbs = [{ id: null, name: f.workspace?.personal ? 'Personal' : root }, ...f.breadcrumb.map((c) => ({ id: c.id, name: c.name })), { id: f.id, name: f.name }];
        subfolders = f.folders;
      }
      place = id;
    } catch {
      // A remembered folder that's gone or no longer reachable: the top level instead.
      if (id !== null) await go(null);
    }
  }

  $effect(() => {
    if (!open) return;
    title = initialTitle;
    description = error = '';
    choosing = false;
    const remembered = localStorage.getItem(KEY);
    go(folderId !== undefined ? folderId : remembered ? remembered : null);
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!title.trim()) return void (error = 'Give it a title.');
    busy = true;
    error = '';
    try {
      const { id: pid } = place ? await library.createProcedure(title.trim(), place, description.trim()) : await library.createProcedure(title.trim(), null, description.trim(), workspaceId);
      localStorage.setItem(KEY, place ?? '');
      open = false;
      router.go(destination(pid));
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="New procedure">
  <form class="stack" onsubmit={submit}>
    <!-- svelte-ignore a11y_autofocus -->
    <label>Title <input bind:value={title} maxlength="200" required autofocus /></label>
    <div class="stack-tight">
      <div class="row wrap">
        <span class="grow small">In: <strong>{crumbs.map((c) => c.name).join(' › ') || '…'}</strong></span>
        <button type="button" class="button small" aria-expanded={choosing} onclick={() => (choosing = !choosing)}>{choosing ? 'Done' : 'Change'}</button>
      </div>
      {#if choosing}
        <div class="card stack-tight folder-pick">
          {#if crumbs.length > 1}
            <nav class="crumbs small" aria-label="Folder">
              {#each crumbs as c, i (c.id ?? 'root')}
                {#if i}<span aria-hidden="true">›</span>{/if}
                {#if i === crumbs.length - 1}<span aria-current="location">{c.name}</span>
                {:else}<button type="button" class="link-button" onclick={() => go(c.id)}>{c.name}</button>{/if}
              {/each}
            </nav>
          {/if}
          {#if subfolders.length}
            <ul class="plain-list" aria-label="Folders here">
              {#each subfolders.filter((f) => !f.inactive) as f (f.id)}
                <li><button type="button" class="link-button" onclick={() => go(f.id)}>📁 {f.name}</button></li>
              {/each}
            </ul>
          {:else}
            <p class="small muted">No folders inside. It will go here.</p>
          {/if}
        </div>
      {/if}
    </div>
    <details>
      <summary class="small">Add a description</summary>
      <label>Description <textarea bind:value={description} rows="3" maxlength="5000"></textarea></label>
    </details>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy}>Create</button>
    </div>
  </form>
</Dialog>
