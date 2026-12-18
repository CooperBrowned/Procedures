<script lang="ts">
  import { itemName, STATUS_LABEL, type BatchRecord, type GenNode, type ItemView, type TraceNode } from '../inventory/api';
  import { navigate } from '../router.svelte';
  import TraceTree from './TraceTree.svelte';

  // TRC-02 (mode "made"): what's installed in an item, and what its run used up.
  // TRC-03 (mode "went"): the runs an item went into, what they made, and onward.
  let { node, workspaceId, mode }: { node: GenNode | TraceNode; workspaceId: string; mode: 'made' | 'went' } = $props();
  const g = $derived(node as GenNode);
  const t = $derived(node as TraceNode);
</script>

{#snippet item(v: ItemView)}
  <a href={`/w/${workspaceId}/stock/${v.item.id}`} onclick={navigate}>{itemName(v)}</a>
  <!-- What's left only while it's in stock (and a serial item is always one); otherwise what became of it. -->
  {@const inStock = v.item.status === 'ok' || v.item.status === 'damaged'}
  <span class="small muted"><span class="mono">{v.ipn}</span>{#if inStock && v.item.tracking !== 'serial'} · {v.item.qty} {v.unit ?? ''} left{/if}{#if v.item.status !== 'ok'} · {STATUS_LABEL[v.item.status]}{/if}</span>
{/snippet}

{#snippet batch(b: BatchRecord)}
  <li class="small">Batch {b.number}{b.part_name ? ` of ${b.part_name}` : ''}: {b.mixed} made, {b.waste} wasted</li>
{/snippet}

{#snippet run(id: string)}
  <a href={`/r/${id}`} onclick={navigate}>the run</a>
{/snippet}

<div class="trace-node">
  {@render item(node)}
  {#if mode === 'made'}
    {#if g.run_id}
      <div class="small">Made by {@render run(g.run_id)}{g.consumed?.length ? ', using:' : '.'}</div>
      {#if g.batches?.length}<ul class="trace-batches">{#each g.batches as b (b.id)}{@render batch(b)}{/each}</ul>{/if}
      {#if g.consumed?.length}
        <ul class="trace-list">
          {#each g.consumed as c (c.node.item.id)}
            <li>{#if c.node.item.tracking !== 'serial'}<span class="small">{c.qty} {c.node.unit ?? ''} of</span> {/if}<TraceTree node={c.node} {workspaceId} {mode} /></li>
          {/each}
        </ul>
      {/if}
    {/if}
    {#if g.installed?.length}
      <div class="small">Installed in it:</div>
      <ul class="trace-list">
        {#each g.installed as c (c.item.id)}<li><TraceTree node={c} {workspaceId} {mode} /></li>{/each}
      </ul>
    {/if}
  {:else}
    {#if t.used_in?.length}
      <ul class="trace-list">
        {#each t.used_in as u (u.run_id)}
          <li>
            <div class="small">{u.qty} {node.unit ?? ''} used in {@render run(u.run_id)}{u.made.length ? ', which made:' : '.'}</div>
            {#if u.batches.length}<ul class="trace-batches">{#each u.batches as b (b.id)}{@render batch(b)}{/each}</ul>{/if}
            {#if u.made.length}
              <ul class="trace-list">
                {#each u.made as m (m.item.id)}<li><TraceTree node={m} {workspaceId} {mode} /></li>{/each}
              </ul>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if t.installed_in}
      <div class="small">Installed in:</div>
      <ul class="trace-list"><li><TraceTree node={t.installed_in} {workspaceId} {mode} /></li></ul>
    {/if}
  {/if}
</div>
