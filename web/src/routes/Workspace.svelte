<script lang="ts">
  import { isNoAccess, library, ROLE_LABEL, workspaces, type WorkspaceDetail } from '../lib/api';
  import ImportDialog from '../lib/components/ImportDialog.svelte';
  import ItemList from '../lib/components/ItemList.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { confirmAction, feedback } from '../lib/ui/feedback.svelte';
  import { flag, setFlag } from '../lib/urlstate';

  // WS-01: a workspace's root. Its members see everything in it at their workspace role (WS-04).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let error = $state('');
  let noAccess = $state(false);
  const showInactive = $derived(flag('inactive'));
  const dialogs = $state({ procedure: false, folder: false, rename: false, import: false });

  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));
  const isAdmin = $derived(ws?.role === 'admin');

  async function load() {
    try {
      const detail = await workspaces.get(id, showInactive);
      // The personal workspace lives at "/" (WS-03).
      if (detail.personal) return router.go('/', { replace: true });
      ws = detail;
      error = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void showInactive;
    load();
  });

  async function setArchived(archived: boolean) {
    if (!ws) return;
    if (archived) {
      const ok = await confirmAction({
        title: `Archive ${ws.name}?`,
        message: 'Everything in it becomes read-only for every member, and it’s hidden from the workspace list. An admin can unarchive it at any time. Nothing is deleted.',
        confirmLabel: 'Archive',
      });
      if (!ok) return;
    }
    try {
      await workspaces.update(id, { archived });
      feedback.toast(archived ? 'Workspace archived' : 'Workspace unarchived');
      await load();
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e));
    }
  }
</script>

{#if noAccess}
  <section class="stack">
    <PageHeader title="No access" />
    <p>You’re not a member of this workspace, or it doesn’t exist. Ask one of its admins to add you or send you an invite link.</p>
    <p><a href="/w" onclick={navigate}>Your workspaces</a></p>
  </section>
{:else if ws}
  <section class="stack">
    <PageHeader title={ws.name}>
      {#snippet crumbs()}
        <nav class="crumbs small" aria-label="Location"><a href="/w" onclick={navigate}>Workspaces</a></nav>
      {/snippet}
      {#snippet status()}
        {#if ws!.archived}<span class="tag">Archived</span>{/if}
      {/snippet}
      {#snippet meta()}
        You’re {ws!.role === 'admin' ? 'an' : 'a'} {ROLE_LABEL[ws!.role!].toLowerCase()} here ·
        <a href={`/w/${id}/members`} onclick={navigate}>Members{isAdmin ? ' & invite links' : ''}</a> ·
        <a href={`/w/${id}/parts`} onclick={navigate}>Parts</a> ·
        <a href={`/w/${id}/stock`} onclick={navigate}>Stock</a>
      {/snippet}
      {#snippet actions()}
        {#if canEdit}<button class="button primary" onclick={() => (dialogs.procedure = true)}>New procedure</button>{/if}
        <Menu
          items={[
            { label: 'New folder', onselect: () => (dialogs.folder = true), hidden: !canEdit },
            { label: 'Import procedure…', onselect: () => (dialogs.import = true), hidden: !canEdit },
            { label: 'Parts', onselect: () => router.go(`/w/${id}/parts`) },
            { label: 'Stock', onselect: () => router.go(`/w/${id}/stock`) },
            { label: 'Members & invite links', onselect: () => router.go(`/w/${id}/members`) },
            { label: 'Rename workspace', onselect: () => (dialogs.rename = true), hidden: !isAdmin || ws!.archived },
            { label: 'Archive workspace', onselect: () => setArchived(true), hidden: !isAdmin || ws!.archived },
            { label: 'Unarchive workspace', onselect: () => setArchived(false), hidden: !isAdmin || !ws!.archived },
          ]}
        />
      {/snippet}
    </PageHeader>

    {#if ws.archived}
      <p class="notice small">This workspace is archived, so everything in it is read-only.</p>
    {/if}

    <div class="row wrap">
      <h2 class="grow">Procedures and folders</h2>
      <label class="chip-toggle"><input type="checkbox" checked={showInactive} onchange={(e) => setFlag('inactive', (e.currentTarget as HTMLInputElement).checked)} /> Show inactive</label>
    </div>
    <ItemList folders={ws.folders} procedures={ws.procedures} empty={canEdit ? 'Nothing here yet. Create a procedure or folder to get started.' : 'Nothing here yet.'} />
  </section>

  <ImportDialog bind:open={dialogs.import} workspaceId={id} />
  <NameDialog
    bind:open={dialogs.procedure}
    title="New procedure"
    label="Title"
    submitLabel="Create"
    onsubmit={async (title) => {
      const { id: pid } = await library.createProcedure(title, null, '', id);
      router.go(`/p/${pid}/rev/A`);
    }}
  />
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
  <NameDialog
    bind:open={dialogs.rename}
    title="Rename workspace"
    label="Name"
    initial={ws.name}
    maxlength={100}
    onsubmit={async (name) => {
      await workspaces.update(id, { name });
      await load();
    }}
  />
{:else}
  <LoadState {error} onretry={load} />
{/if}
