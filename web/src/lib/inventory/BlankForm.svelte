<script lang="ts">
  import SizeFields from './SizeFields.svelte';
  import { blankFrom, dimsOf, type Blank, type Shape } from './raw';

  // RAW-09: a raw-material demand: the size of the blank cut for each one, and how many. What
  // must match exactly (plate thickness, tube OD and wall) is said, the rest is "at least".
  let {
    shape,
    name,
    blank = null,
    qty = '1',
    saveLabel = 'Save',
    onsave,
    oncancel,
  }: {
    shape: Shape;
    name: string;
    blank?: Blank | null;
    qty?: string;
    saveLabel?: string;
    onsave: (blank: Blank, qty: string) => void;
    oncancel?: () => void;
  } = $props();

  let mm = $state<Record<string, string | null>>({});
  // svelte-ignore state_referenced_locally
  let count = $state(String(Number(qty) || 1));
  // svelte-ignore state_referenced_locally
  const initial = blank ? dimsOf(blank) : {};
  const next = $derived(blankFrom(shape, mm));
  const n = $derived(Number(count));
  const countOk = $derived(Number.isInteger(n) && n > 0 && n <= 1_000_000);
  const rule = $derived(
    shape === 'plate'
      ? 'The thickness must match exactly (¼ in won’t do for 6 mm); a piece at least this long and wide fits.'
      : shape === 'tube'
        ? 'The OD and wall must match exactly; a piece at least this long fits.'
        : 'Any piece at least this big fits.',
  );

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (next && countOk) onsave(next, String(n));
  }
</script>

<form class="blank-form stack-tight" onsubmit={submit} aria-label={`Blank cut from ${name}`}>
  <SizeFields {shape} bind:values={mm} legend={`Blank cut from ${name}`} {initial} />
  <p class="small muted">{rule}</p>
  <div class="row wrap">
    <label class="blank-count">Blanks <input inputmode="numeric" bind:value={count} aria-invalid={countOk ? undefined : 'true'} required /></label>
    <button class="button primary small" type="submit" disabled={!next || !countOk}>{saveLabel}</button>
    {#if oncancel}<button class="button small" type="button" onclick={oncancel}>Cancel</button>{/if}
  </div>
</form>
