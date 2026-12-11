<script lang="ts">
  import ScanPick from '../scan/ScanPick.svelte';
  import { locationOptions, type Location } from './api';

  // Pick a location from the tree (active ones only), shown as its full path. With a workspace,
  // the last places used on this device come first as one-tap chips, and a label can be scanned
  // (docs/ui-flows/stock/add-stock-that-arrived.md).
  let {
    locations,
    value = $bindable(''),
    label = 'Location',
    exclude = [],
    recent = [],
    workspaceId,
  }: { locations: Location[]; value: string; label?: string; exclude?: string[]; recent?: string[]; workspaceId?: string } = $props();
  const options = $derived(locationOptions(locations).filter((o) => !exclude.includes(o.id)));
  const chips = $derived(recent.map((id) => options.find((o) => o.id === id)).filter((o) => o !== undefined));
  const short = (label: string) => label.split(' › ').at(-1) ?? label;
  let scanning = $state(false);
  let scanError = $state('');
</script>

<div class="stack-tight">
  <label>
    {label}
    <select bind:value required>
      <option value="" disabled>Choose…</option>
      {#each options as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
    </select>
  </label>
  {#if chips.length || workspaceId}
    <div class="pick-chips" role="group" aria-label="Quick picks">
      {#each chips as c (c.id)}
        <button type="button" class="pick-chip" aria-pressed={value === c.id} title={c.label} onclick={() => (value = c.id)}>{short(c.label)}</button>
      {/each}
      {#if workspaceId}<button type="button" class="pick-chip" onclick={() => ((scanError = ''), (scanning = true))}>Scan location</button>{/if}
    </div>
    {#if scanError}<p class="field-error" role="alert">{scanError}</p>{/if}
  {/if}
</div>
{#if workspaceId}
  <ScanPick
    bind:open={scanning}
    {workspaceId}
    kind="location"
    title="Scan a location label"
    onpick={(id) => {
      if (options.some((o) => o.id === id)) value = id;
      else scanError = 'That location is inactive or can’t be used here.';
    }}
  />
{/if}
