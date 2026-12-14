<script lang="ts">
  import { library, workspaces, type Kind, type WorkspaceSummary, type WsInfo } from '../api';
  import Dialog from './Dialog.svelte';

  // WS-10: move a procedure to another workspace, where you're an editor (as you must be in this
  // one). Categories are a workspace's own, so it arrives not filed (PROC-03).
  let {
    open = $bindable(false),
    kind,
    id,
    name,
    workspace = null,
    onmoved,
  }: { open: boolean; kind: Kind; id: string; name: string; workspace?: WsInfo | null; onmoved?: () => void } = $props();

  let spaces = $state<WorkspaceSummary[] | null>(null);
  let target = $state('');
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (!open) return;
    error = '';
    target = '';
    spaces = null;
    workspaces
      .list()
      .then((list) => (spaces = list.filter((w) => !w.archived && (w.role === 'editor' || w.role === 'admin') && w.id !== workspace?.id)))
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });

  const label = (w: { personal: boolean; name: string }) => (w.personal ? 'Personal' : w.name);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!target) return;
    busy = true;
    error = '';
    try {
      await library.move(kind, id, target);
      open = false;
      onmoved?.();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={`Move "${name}"`}>
  <form class="stack" onsubmit={submit}>
    <p class="muted small">
      It’s in {workspace ? label(workspace) : 'another workspace'}. Moving it takes its revisions and runs along; it arrives without a category,
      since categories belong to a workspace.
    </p>
    {#if spaces === null && !error}
      <p class="muted">Loading…</p>
    {:else if spaces && !spaces.length}
      <p class="muted">There’s no other workspace where you can edit.</p>
    {:else if spaces}
      <label>
        Move to
        <select bind:value={target} required>
          <option value="" disabled>Choose a workspace</option>
          {#each spaces as w (w.id)}<option value={w.id}>{label(w)}</option>{/each}
        </select>
      </label>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy || !target}>Move</button>
    </div>
  </form>
</Dialog>
