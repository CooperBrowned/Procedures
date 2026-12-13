<script lang="ts">
  // UI-08 / INV-06: a list's order, captioned "Sort" so it doesn't read as a filter. The default
  // (the first option unless `defaultValue` says otherwise) is sent as no `sort` at all.
  let {
    options,
    label,
    value,
    defaultValue,
    onchange,
  }: {
    options: readonly { value: string; label: string }[];
    label: string;
    value: string | null | undefined;
    defaultValue?: string;
    onchange: (v: string | null) => void;
  } = $props();
  const fallback = $derived(defaultValue ?? options[0]!.value);
  const current = $derived(value && options.some((o) => o.value === value) ? value : fallback);
</script>

<label class="sort-pick">
  <span class="sort-caption" aria-hidden="true">Sort</span>
  <select
    class="sort-select"
    aria-label={label}
    value={current}
    onchange={(e) => {
      const v = (e.currentTarget as HTMLSelectElement).value;
      onchange(v === fallback ? null : v);
    }}
  >
    {#each options as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
  </select>
</label>
