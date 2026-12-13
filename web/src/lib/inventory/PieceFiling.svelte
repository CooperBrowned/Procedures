<script lang="ts">
  import CategoryPicker from './CategoryPicker.svelte';
  import type { YearTree } from './api';

  // RAW-12: where a raw-material piece is filed (any level of the tree, not just a leaf), and
  // whether it's kept for parts filed there.
  let { tree, category = $bindable(''), reserved = $bindable(false) }: { tree: YearTree; category: string; reserved: boolean } = $props();
</script>

<div class="stack-tight piece-filing">
  <CategoryPicker {tree} bind:value={category} label="Filed under" anyLevel />
  <label class="row">
    <input type="checkbox" bind:checked={reserved} disabled={!category} />
    Reserved for parts in this category
  </label>
  <p class="small muted">
    {reserved
      ? 'Only parts filed here, or under here, can use it. Build checks and runs for anything else skip it.'
      : 'Any part can use it.'}
  </p>
</div>
