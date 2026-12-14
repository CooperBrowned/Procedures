<script lang="ts">
  import { categoryChoices } from '../inventory/categories';
  import type { TreeResponse } from '../inventory/api';

  // PROC-03, RUN-24: pick a category of the workspace's tree to file something under, or none.
  let { value = $bindable(''), tree, label = 'Category' }: { value: string; tree: TreeResponse | null; label?: string } = $props();
  const choices = $derived(categoryChoices(tree));
</script>

<label>
  {label}
  <select bind:value>
    <option value="">Not filed</option>
    {#each choices as c (c.id)}<option value={c.id}>{c.label}</option>{/each}
  </select>
</label>
