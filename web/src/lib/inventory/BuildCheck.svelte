<script lang="ts">
  import { onDestroy } from 'svelte';
  import { inventory, type BuildCheckView } from './api';
  import { blankText } from './raw';
  import type { InventoryLive } from './live.svelte';
  import BuildTimeline from './BuildTimeline.svelte';

  // BOM-06: can we build N of this revision from available stock? Per line: needed, on hand,
  // short; plus the most that can be built. Mixes are expanded into their ingredients. Then
  // BOM-09: how long N would take to build if started today. Both load only when it's open.
  let {
    live,
    workspaceId,
    partId,
    revId,
    hasBom,
  }: { live: InventoryLive; workspaceId: string; partId: string; revId: string; hasBom: boolean } = $props();

  let qty = $state('1');
  let check = $state<BuildCheckView | null>(null);
  let error = $state('');
  let open = $state(false);

  async function run() {
    try {
      check = await inventory(workspaceId).buildCheck(partId, revId, qty.trim() || '1');
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    if (!open || !hasBom) return;
    void [qty, revId];
    const t = setTimeout(run, 250);
    return () => clearTimeout(t);
  });
  // svelte-ignore state_referenced_locally
  const off = live.on({ stock: () => open && hasBom && run() });
  onDestroy(off);
  const shortLines = $derived(check?.lines.filter((l) => l.need.short !== '0') ?? []);
</script>

<details class="build-check" bind:open>
  <summary>Can we build it?</summary>
  <div class="stack-tight">
    <label class="row">Build <input class="short" bind:value={qty} inputmode="decimal" aria-label="How many to build" /></label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if check}
      <p data-testid="max-buildable">
        <strong>{check.max_buildable}</strong> can be built from available stock.
        {#if shortLines.length}<span class="low-note">Short of {shortLines.length} {shortLines.length === 1 ? 'part' : 'parts'} for {check.qty}.</span>{:else if check.lines.length}Everything’s here for {check.qty}.{/if}
      </p>
      <!-- RAW-12: stock reserved for other categories isn't counted; say it's there. -->
      {#if check.max_with_reserved}
        <p class="small reserved-note" data-testid="max-with-reserved">
          <strong>{check.max_with_reserved}</strong> could be built using stock reserved for other categories.
        </p>
      {/if}
      {#if check.lines.length}
        <div class="table-wrap">
          <table class="bom-table">
            <thead><tr><th>Part</th><th>Needed</th><th>Available</th><th>Short</th></tr></thead>
            <tbody>
              {#each check.lines as l, i (`${l.need.part_id}-${l.need.revision_id}-${i}`)}
                <tr class:short-row={l.need.short !== '0'}>
                  <td data-label="Part">
                    <span class="mono small">{l.ipn}</span> {l.name}
                    <!-- RAW-09: counted in blanks of this size, as the pieces that fit would give. -->
                    {#if l.need.blank}<div class="small muted" data-testid="check-blank">Blanks {blankText(l.need.blank)}</div>{/if}
                  </td>
                  <td data-label="Needed">{l.need.need}{l.unit && l.unit !== 'ea' ? ` ${l.unit}` : ''}{#if l.need.split_per}<div class="small muted" data-testid="check-split">each gives {l.need.split_per}</div>{/if}</td>
                  <td data-label="Available">
                    {l.need.have}{l.unit && l.unit !== 'ea' ? ` ${l.unit}` : ''}
                    <!-- RAW-10: pieces already the blank's size need no cuts. -->
                    {#if Number(l.need.have_preferred) > 0}<span class="small muted" data-testid="check-preferred">({l.need.have_preferred} preferred)</span>{/if}
                    {#if l.reserved_elsewhere && l.reserved_for}
                      {@const cats = l.reserved_for}
                      <!-- One entry per category, not per piece; past two, a count that opens the list. -->
                      {#if cats.length <= 2}
                        <div class="small muted" data-testid="check-reserved">
                          +{l.reserved_elsewhere} reserved for {#each cats as r, j (r.path.join('/'))}{j ? ', ' : ''}<span title={r.path.join(' › ')}>{r.path.at(-1)}</span>{cats.length > 1 ? ` (${r.qty})` : ''}{/each}
                        </div>
                      {:else}
                        <details class="small muted reserved-more" data-testid="check-reserved">
                          <summary>+{l.reserved_elsewhere} reserved for {cats.length} other categories</summary>
                          <ul>{#each cats as r (r.path.join('/'))}<li>{r.path.join(' › ')}: {r.qty}</li>{/each}</ul>
                        </details>
                      {/if}
                    {/if}
                  </td>
                  <td data-label="Short">{l.need.short === '0' ? '—' : `${l.need.short}${l.unit && l.unit !== 'ea' ? ` ${l.unit}` : ''}`}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    {/if}
    {#if open}<BuildTimeline {live} {workspaceId} {partId} {revId} qty={qty.trim() || '1'} />{/if}
  </div>
</details>
