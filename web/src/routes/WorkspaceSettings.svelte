<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import { isNoAccess, ROLE_LABEL, workspaces, type Member, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';
  import { confirmAction, feedback } from '../lib/ui/feedback.svelte';
  import { current } from '../lib/workspace/current.svelte';

  // docs/ui-flows/navigation.md §3 (More › Workspace settings): everyone can open it, and leave
  // from it; admins also rename and archive (WS-05, WS-09).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let members = $state<Member[]>([]);
  let error = $state('');
  let nameDraft = $state('');

  const isAdmin = $derived(ws?.role === 'admin');
  const me = $derived(members.find((m) => m.user_id === session.me?.id));
  const admins = $derived(members.filter((m) => m.role === 'admin' && m.user_id).length);
  const lastAdmin = $derived(me?.role === 'admin' && admins <= 1);

  async function load() {
    try {
      const w = await workspaces.get(id);
      // A name being typed isn't replaced when the page catches up (NFR-06).
      if (!ws || nameDraft === ws.name) nameDraft = w.name;
      ws = w;
      members = await workspaces.members(id);
      error = '';
    } catch (e) {
      error = isNoAccess(e) ? 'You’re not a member of this workspace.' : e instanceof Error ? e.message : String(e);
    }
  }
  savedFirst(load);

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
      await current.load(true);
      await load();
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e));
    }
  }

  async function leave() {
    if (!ws || !me) return;
    const ok = await confirmAction({
      title: `Leave ${ws.name}?`,
      message: 'You’ll lose access to everything in this workspace right away, unless something is shared with you directly. An admin can add you back.',
      confirmLabel: 'Leave',
      danger: true,
    });
    if (!ok) return;
    try {
      await workspaces.removeMember(id, me.id);
      current.forget(id);
      router.go('/', { replace: true });
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e));
    }
  }
</script>

{#if ws && !error}
  <section class="stack settings-page">
    <PageHeader title="Workspace settings" />

    <div class="card stack">
      <h2>Name</h2>
      {#if isAdmin && !ws.archived}
        <!-- rename-workspace.md: the field itself, Enter or Save. -->
        <form
          class="row wrap"
          onsubmit={async (e) => {
            e.preventDefault();
            const name = nameDraft.trim();
            if (!name || name === ws!.name) return;
            const ok = await feedback.attempt(async () => {
              await workspaces.update(id, { name });
              return true;
            });
            if (ok) {
              await current.load(true);
              await load();
              feedback.toast('Renamed');
            }
          }}
        >
          <label class="grow"><span class="sr-only">Workspace name</span><input bind:value={nameDraft} maxlength="100" required /></label>
          <button class="button" disabled={!nameDraft.trim() || nameDraft.trim() === ws.name}>Save</button>
        </form>
      {:else}
        <p>{ws.personal ? 'Personal' : ws.name}</p>
      {/if}
      <p class="muted small">
        {#if ws.personal}Your personal workspace: only you can see it.{:else}You’re {ws.role === 'admin' ? 'an' : 'a'} {ROLE_LABEL[ws.role!].toLowerCase()} here.{/if}
        {#if !isAdmin && !ws.personal}Only its admins can rename or archive it.{/if}
      </p>
    </div>

    {#if !ws.personal}
      <div class="card stack">
        <h2>Archive</h2>
        {#if ws.archived}
          <p>This workspace is archived: everything in it is read-only, and it’s hidden from the workspace list.</p>
          {#if isAdmin}<div class="row"><button class="button" onclick={() => setArchived(false)}>Unarchive</button></div>{/if}
        {:else}
          <p class="muted small">Archiving makes everything read-only and hides the workspace. Nothing is deleted, and it can be undone.</p>
          {#if isAdmin}<div class="row"><button class="button" onclick={() => setArchived(true)}>Archive workspace</button></div>{/if}
        {/if}
      </div>

      <div class="card stack">
        <h2>Leave</h2>
        {#if lastAdmin}
          <p class="muted small">You’re its only admin, so you can’t leave until you make someone else an admin on the <a href={`/w/${id}/members`} onclick={navigate}>Members</a> page.</p>
        {:else}
          <p class="muted small">You’ll lose access to everything in it. An admin can add you back.</p>
          <div class="row"><button class="button danger" onclick={leave}>Leave workspace</button></div>
        {/if}
      </div>
    {/if}
  </section>

{:else}
  <LoadState {error} onretry={load} />
{/if}
