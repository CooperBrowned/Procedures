<script lang="ts">
  import { untrack } from 'svelte';
  import { lenIn, lenUnit, parseLen, setLenUnit, shapeInfo, type Dim, type LenUnit, type Shape } from './raw';

  // RAW-03: a piece's or a blank's dimensions, typed in inches or mm (the switch is remembered on
  // this device, inches by default). Fractions work (`1 1/2`, `3/8`) and a unit typed after the
  // number wins (`38 mm`). `values` is each dimension in mm, null while empty or not a length.
  let {
    shape,
    values = $bindable({}),
    legend,
    initial = {},
    required = true,
    only,
  }: { shape: Shape; values?: Record<string, string | null>; legend: string; initial?: Record<string, string>; required?: boolean; only?: Dim[] } = $props();

  let unit = $state<LenUnit>(lenUnit());
  let texts = $state<Record<string, string>>({});
  // `only`: these fields instead of the shape's (a cut's one length, say).
  const dims = $derived(only ?? shapeInfo(shape).dims);

  // A new shape (or a new prefill) starts the fields again.
  $effect(() => {
    const d = dims;
    const init = initial;
    untrack(() => {
      texts = Object.fromEntries(d.map((x) => [x.key, init[x.key] ? lenIn(init[x.key]!, unit) : '']));
    });
  });
  $effect(() => {
    values = Object.fromEntries(dims.map((x) => [x.key, parseLen(texts[x.key] ?? '', unit)]));
  });

  function switchTo(u: LenUnit) {
    if (u === unit) return;
    for (const x of dims) {
      const mm = parseLen(texts[x.key] ?? '', unit);
      if (mm) texts[x.key] = lenIn(mm, u);
    }
    unit = u;
    setLenUnit(u);
  }

  function hint(key: string): { text: string; bad: boolean } | null {
    const t = (texts[key] ?? '').trim();
    if (!t) return null;
    const mm = parseLen(t, unit);
    if (!mm) return { text: 'Not a length', bad: true };
    return { text: unit === 'in' && !/mm\s*$/i.test(t) ? `${Number(mm).toFixed(2)} mm` : `${(Number(mm) / 25.4).toFixed(3)} in`, bad: false };
  }
</script>

<fieldset class="size-fields stack-tight" aria-label={legend}>
  <div class="row size-head">
    <span class="small muted">{legend}</span>
    <div class="seg seg-small" role="group" aria-label={`${legend} units`}>
      <button type="button" class="seg-btn" aria-pressed={unit === 'in'} onclick={() => switchTo('in')}>in</button>
      <button type="button" class="seg-btn" aria-pressed={unit === 'mm'} onclick={() => switchTo('mm')}>mm</button>
    </div>
  </div>
  <div class="field-grid size-grid">
    {#each dims as d (d.key)}
      {@const h = hint(d.key)}
      <label>
        {d.label}
        <input
          bind:value={texts[d.key]}
          inputmode="decimal"
          autocomplete="off"
          {required}
          placeholder={unit === 'in' ? 'e.g. 1 1/2' : 'e.g. 38.1'}
          aria-invalid={h?.bad ? 'true' : undefined}
        />
        <span class="small" class:muted={!h?.bad} class:error-text={h?.bad} aria-live="polite">{h?.text ?? ` `}</span>
      </label>
    {/each}
  </div>
</fieldset>
