<script lang="ts">
  import { numbered, type RevisionContent } from '../editor/content';
  import ImageViewer from './ImageViewer.svelte';
  import Markdown from './Markdown.svelte';
  import VerificationSummary from './VerificationSummary.svelte';

  // Read-only rendering of revision content: locked revisions, history previews, import picker.
  let {
    content,
    selectable = false,
    selected = $bindable(new Set<string>()),
  }: { content: RevisionContent; selectable?: boolean; selected?: Set<string> } = $props();

  let viewing = $state<{ src: string; alt: string } | null>(null);
  const rows = $derived(numbered(content));

  function toggle(id: string, on: boolean) {
    const next = new Set(selected);
    if (on) next.add(id);
    else next.delete(id);
    selected = next;
  }
</script>

{#if rows.length === 0}
  <p class="card empty muted">This revision has no steps yet.</p>
{:else}
  <ol class="rev-view">
    {#each rows as { number, node, parent } (node.id)}
      <li class="card rev-node" class:substep={parent !== null}>
        <div class="row">
          {#if selectable}
            <input type="checkbox" checked={selected.has(node.id)} onchange={(e) => toggle(node.id, (e.currentTarget as HTMLInputElement).checked)} aria-label={`Select ${number} ${node.title}`} />
          {/if}
          <h3 class="grow"><span class="num">{number}</span> {node.title || 'Untitled step'}</h3>
        </div>
        {#if node.instructions}
          <Markdown source={node.instructions} onimage={(src, alt) => (viewing = { src, alt })} />
        {/if}
        {#if node.verifications.length}
          <ul class="vsum-list">
            {#each node.verifications as v (v.id)}<VerificationSummary {v} />{/each}
          </ul>
        {/if}
      </li>
    {/each}
  </ol>
{/if}

<ImageViewer bind:image={viewing} />
