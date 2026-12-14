<script lang="ts">
  import { categoryTree } from '../inventory/categories';
  import type { TreeResponse } from '../inventory/api';
  import CategorySelect from './CategorySelect.svelte';
  import Dialog from './Dialog.svelte';

  // PROC-03, RUN-24: file a procedure or a run under one of its workspace's categories.
  let {
    open = $bindable(false),
    workspaceId,
    current,
    what,
    onsave,
  }: {
    open: boolean;
    workspaceId: string;
    current: string | null;
    /** "procedure" or "run", for the wording. */
    what: string;
    onsave: (categoryId: string) => Promise<void>;
  } = $props();

  let tree = $state<TreeResponse | null>(null);
  let value = $state('');
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (!open) return;
    value = current ?? '';
    error = '';
    categoryTree(workspaceId, true).then((t) => (tree = t));
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = '';
    try {
      await onsave(value);
      open = false;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Category">
  <form class="stack" onsubmit={submit}>
    <p class="muted small">Categories are the workspace’s, the same ones parts are filed under. Filing this {what} is optional.</p>
    {#if tree && !tree.tree.categories.length}
      <p class="muted small">This workspace has no categories yet. An admin sets them up under Parts › ⋯ › Categories &amp; part numbers.</p>
    {:else}
      <CategorySelect bind:value {tree} />
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy || !tree}>Save</button>
    </div>
  </form>
</Dialog>
