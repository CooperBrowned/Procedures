<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import { router } from '../router.svelte';
  import CategoryPicker from './CategoryPicker.svelte';
  import { inventory, type Kind, type TreeResponse } from './api';

  // PART-24 (copy-a-part.md): nothing is created, and no part number used, until Create. The copy
  // starts with the original's name and category, both changeable, and the number it will get.
  let {
    open = $bindable(false),
    workspaceId,
    tree,
    source,
  }: { open: boolean; workspaceId: string; tree: TreeResponse; source: { id: string; name: string; kind: Kind; categoryId: string | null; isMix?: boolean } } = $props();

  let name = $state('');
  let categoryId = $state('');
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (!open) return;
    name = `Copy of ${source.name}`.slice(0, 200);
    categoryId = source.categoryId && tree.info[source.categoryId]?.leaf ? source.categoryId : '';
    error = '';
  });
  const preview = $derived(categoryId ? (source.kind === 'designed' ? (source.isMix ? tree.info[categoryId]?.next_mix : tree.info[categoryId]?.next_designed) : source.kind === 'raw' ? tree.info[categoryId]?.next_raw : tree.info[categoryId]?.next_catalogue) : null);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!name.trim()) return void (error = 'Give the copy a name.');
    if (!categoryId) return void (error = 'Pick a category for the copy.');
    busy = true;
    error = '';
    try {
      const r = await inventory(workspaceId).copy(source.id, { name: name.trim(), category_id: categoryId });
      open = false;
      router.go(`/w/${workspaceId}/parts/${r.part.id}`);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Copy to a new part">
  <form class="stack" onsubmit={submit}>
    <label>Name <input bind:value={name} maxlength="200" required /></label>
    <CategoryPicker tree={tree.tree} bind:value={categoryId} />
    {#if preview}<p class="small">Will be <strong class="mono">{preview}</strong></p>{/if}
    <p class="small muted">
      Copies the description, parameters, {source.kind === 'designed' ? 'BOM, ' : ''}notes and alternates. Stock, suppliers and history stay with {source.name}.
    </p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy}>Create</button>
    </div>
  </form>
</Dialog>
