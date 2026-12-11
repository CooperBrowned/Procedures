<script lang="ts">
  import { childrenOf, pathOf, type YearTree } from './api';

  // IPN-10: one dropdown per level, each offering only the children of the choice above it,
  // ending at a leaf. `value` is the chosen leaf, or '' until one is reached.
  let { tree, value = $bindable(''), label = 'Category' }: { tree: YearTree; value: string; label?: string } = $props();

  // The chosen path, which may stop above a leaf while someone is still choosing.
  let path = $state<string[]>([]);
  $effect(() => {
    // Follow outside changes to `value`: a preselected category, or a reset to ''.
    if (value) {
      const want = pathOf(tree, value).map((c) => c.id);
      if (want.join('/') !== path.join('/')) path = want;
    } else if (path.length && !childrenOf(tree, path.at(-1)!).length) {
      path = [];
    }
  });

  const levels = $derived.by(() => {
    const out: { options: ReturnType<typeof childrenOf>; selected: string }[] = [];
    let parent: string | null = null;
    for (let i = 0; i < 10; i++) {
      const options = childrenOf(tree, parent);
      if (!options.length) break;
      const selected = path[i] ?? '';
      out.push({ options, selected });
      if (!selected) break;
      parent = selected;
    }
    return out;
  });

  function choose(level: number, id: string) {
    path = [...path.slice(0, level), ...(id ? [id] : [])];
    value = id && !childrenOf(tree, id).length ? id : '';
  }
</script>

<fieldset class="cat-picker">
  <legend>{label}</legend>
  <div class="row wrap">
    {#each levels as lvl, i (i)}
      <select aria-label={i === 0 ? label : `${label}, level ${i + 1}`} value={lvl.selected} onchange={(e) => choose(i, (e.currentTarget as HTMLSelectElement).value)}>
        <option value="" disabled={i === 0}>{i === 0 ? 'Choose…' : '—'}</option>
        {#each lvl.options as c (c.id)}<option value={c.id}>{c.code} · {c.name}</option>{/each}
      </select>
    {/each}
  </div>
</fieldset>
