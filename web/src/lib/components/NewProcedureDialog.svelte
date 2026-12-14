<script lang="ts">
  import { library } from '../api';
  import { categoryTree } from '../inventory/categories';
  import type { TreeResponse } from '../inventory/api';
  import { router } from '../router.svelte';
  import CategorySelect from './CategorySelect.svelte';
  import Dialog from './Dialog.svelte';

  // create-procedure.md: a title, a category to file it under (optional, PROC-03) and an optional
  // description. The category is the one being browsed, else the one last used on this device.
  let {
    open = $bindable(false),
    workspaceId,
    categoryId,
    initialTitle = '',
    destination = (pid: string) => `/p/${pid}/rev/A`,
  }: {
    open: boolean;
    workspaceId: string;
    /** The category on screen; undefined = the remembered one. */
    categoryId?: string | null;
    initialTitle?: string;
    destination?: (procedureId: string) => string;
  } = $props();

  const KEY = $derived(`procedures.newProcedureCategory:${workspaceId}`);

  let title = $state('');
  let description = $state('');
  let category = $state('');
  let tree = $state<TreeResponse | null>(null);
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (!open) return;
    title = initialTitle;
    description = error = '';
    const wanted = categoryId !== undefined ? (categoryId ?? '') : (localStorage.getItem(KEY) ?? '');
    category = '';
    categoryTree(workspaceId).then((t) => {
      tree = t;
      // A remembered category that's since gone: not filed.
      category = t?.tree.categories.some((c) => c.id === wanted) ? wanted : '';
    });
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!title.trim()) return void (error = 'Give it a title.');
    busy = true;
    error = '';
    try {
      const { id: pid } = await library.createProcedure(title.trim(), description.trim(), workspaceId, category || null);
      localStorage.setItem(KEY, category);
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
    {#if tree?.tree.categories.length}<CategorySelect bind:value={category} {tree} />{/if}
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
