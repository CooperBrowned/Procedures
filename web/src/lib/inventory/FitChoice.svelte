<script lang="ts">
  // BOM-10: how a serial part goes into what's made, the same control on a BOM line and in a
  // procedure. `bomUsedUp` (in a procedure) is the BOM's own way, shown beside the choice.
  let {
    name,
    usedUp,
    bomUsedUp = null,
    editable,
    onchange,
  }: { name: string; usedUp: boolean; bomUsedUp?: boolean | null; editable: boolean; onchange?: (usedUp: boolean) => void } = $props();

  const word = (u: boolean) => (u ? 'Used up' : 'Fitted');
  const hint = $derived(
    bomUsedUp === null
      ? usedUp
        ? 'Becomes this part: it can’t come out again.'
        : 'Stays in it, and can be removed later.'
      : bomUsedUp === usedUp
        ? 'As its BOM says.'
        : `Its BOM says ${word(bomUsedUp).toLowerCase()}: this procedure differs.`,
  );
</script>

<div class="fit-choice">
  {#if editable}
    <div class="seg seg-small" role="group" aria-label={`How ${name} goes in`}>
      <button type="button" class="seg-btn" aria-pressed={!usedUp} onclick={() => usedUp && onchange?.(false)}>Fitted</button>
      <button type="button" class="seg-btn" aria-pressed={usedUp} onclick={() => !usedUp && onchange?.(true)}>Used up</button>
    </div>
  {:else}
    <span class="tag tag-muted" data-testid="fit-mode">{word(usedUp)}</span>
  {/if}
  <span class="small muted" data-testid="fit-hint">{hint}</span>
</div>
