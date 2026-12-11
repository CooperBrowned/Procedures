<script lang="ts">
  import { locationOptions, type Location } from './api';

  // Pick a location from the tree (active ones only), shown as its full path.
  let {
    locations,
    value = $bindable(''),
    label = 'Location',
    exclude = [],
  }: { locations: Location[]; value: string; label?: string; exclude?: string[] } = $props();
  const options = $derived(locationOptions(locations).filter((o) => !exclude.includes(o.id)));
</script>

<label>
  {label}
  <select bind:value required>
    <option value="" disabled>Choose…</option>
    {#each options as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
  </select>
</label>
