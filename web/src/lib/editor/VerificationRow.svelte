<script lang="ts">
  import { tick } from 'svelte';
  import type * as Y from 'yjs';
  import { checkPlaceholder, verificationTypeLabel, type VerificationDef, type VerificationType } from './content';
  import { deleteVerification, moveVerification, setVerificationField } from './doc';
  import { useMake } from './make.svelte';
  import { useUndoable } from './undo';

  // EDIT-08..11: one verification's definition. Fields are last-writer-wins map entries.
  let {
    doc,
    nodeId,
    v,
    editable,
    first,
    last,
    number,
    index,
  }: { doc: Y.Doc; nodeId: string; v: VerificationDef; editable: boolean; first: boolean; last: boolean; number: string; index: number } = $props();

  const undoable = useUndoable();
  // MAKE-04/05: part checks pick stock for one input; number checks may set how much was used.
  const make = useMake();
  const linkable = $derived(v.kind.type === 'part' || v.kind.type === 'number');
  const makeInputs = $derived(make?.inputs ?? []);
  const name = $derived(v.label || `verification ${index + 1}`);

  const set = (field: string, value: string | number | boolean | null) => setVerificationField(doc, nodeId, v.id, field, value);
  const DECIMAL = /^[+-]?(\d+(\.\d*)?|\.\d+)$/;
  const num = $derived(v.kind.type === 'number' ? v.kind : null);
  const minAboveMax = $derived(!!num?.min && !!num?.max && DECIMAL.test(num.min) && DECIMAL.test(num.max) && Number(num.min) > Number(num.max));

  // EDIT-10: min, target and max are each optional: tick to use one. A ticked box with no number
  // yet stays ticked on this screen until a number is typed (nothing to save until then).
  type Bound = 'min' | 'target' | 'max';
  let ticked = $state<Partial<Record<Bound, boolean>>>({});
  const isOn = (b: Bound) => ticked[b] ?? (num?.[b] ?? null) !== null;
  const boundLabel: Record<Bound, string> = { min: 'Min', target: 'Target', max: 'Max' };
  // Plain object: element refs needn't be reactive (a $state here would re-run effects forever).
  const inputs: Partial<Record<Bound, HTMLInputElement>> = {};

  async function toggle(b: Bound, on: boolean) {
    ticked = { ...ticked, [b]: on };
    if (!on) set(b, null);
    else {
      await tick();
      inputs[b]?.focus();
    }
  }

  function decimalField(field: Bound, e: Event) {
    const value = (e.currentTarget as HTMLInputElement).value.trim();
    set(field, value === '' ? null : value);
  }

  const bad = (value: string | null) => !!value && !DECIMAL.test(value);

  /** Keyboard alternative to dragging: arrow keys on the handle. */
  function onHandleKey(e: KeyboardEvent) {
    if (e.key === 'ArrowUp' && !first) {
      e.preventDefault();
      moveVerification(doc, nodeId, v.id, -1);
      tick().then(() => document.querySelector<HTMLElement>(`[data-vid="${v.id}"] [data-vdrag]`)?.focus());
    } else if (e.key === 'ArrowDown' && !last) {
      e.preventDefault();
      moveVerification(doc, nodeId, v.id, 1);
      tick().then(() => document.querySelector<HTMLElement>(`[data-vid="${v.id}"] [data-vdrag]`)?.focus());
    }
  }
</script>

<li class="vrow" data-vid={v.id} data-sort-group={`v:${nodeId}`} data-sort-id={v.id} data-sort-parent={v.id} aria-label={`Verification ${index + 1} of step ${number}: ${v.label || 'untitled'}`}>
  <div class="vrow-main">
    {#if editable}
      <button
        type="button"
        class="drag-handle"
        data-vdrag={v.id}
        aria-label={`Reorder ${name}: drag, or use the up and down arrow keys`}
        title="Drag to reorder"
        onkeydown={onHandleKey}>⠿</button
      >
    {/if}
    <label class="vrow-type">
      <span class="sr-only">Type</span>
      <select value={v.kind.type} disabled={!editable} onchange={(e) => set('type', (e.currentTarget as HTMLSelectElement).value as VerificationType)}>
        {#each Object.entries(verificationTypeLabel) as [value, label] (value)}<option {value}>{label}</option>{/each}
      </select>
    </label>
    <label class="vrow-labelwrap">
      <span class="sr-only">{`Label for verification ${index + 1} of step ${number}`}</span>
      <input class="vrow-label" value={v.label} readonly={!editable} placeholder={checkPlaceholder[v.kind.type]} maxlength="200" oninput={(e) => set('label', (e.currentTarget as HTMLInputElement).value)} />
    </label>
    <label class="switch" title="Optional verifications don't block completing the step">
      <input type="checkbox" checked={v.optional} disabled={!editable} aria-label={`${name} is optional`} onchange={(e) => set('optional', (e.currentTarget as HTMLInputElement).checked)} />
      Optional
    </label>
    {#if editable}
      <button class="button icon vrow-remove" aria-label={`Remove ${name}`} onclick={() => undoable(`Removed ${name}`, () => deleteVerification(doc, nodeId, v.id))}>✕</button>
    {/if}
  </div>
  {#if linkable && make?.workspaceId && (v.kind.type === 'part' || makeInputs.length || v.input)}
    <label class="row vrow-input">
      <span class="small">{v.kind.type === 'part' ? 'Stock picked for' : 'Sets how much was used of'}</span>
      <select value={v.input ?? ''} disabled={!editable} onchange={(e) => set('input', (e.currentTarget as HTMLSelectElement).value || null)}>
        <option value="">{v.kind.type === 'part' ? 'Choose a part…' : 'Nothing (just a reading)'}</option>
        {#each makeInputs as i (i.part_id)}<option value={i.part_id}>{i.name}{i.unit ? ` (${i.unit})` : ''}</option>{/each}
        {#if v.input && !makeInputs.some((i) => i.part_id === v.input)}<option value={v.input}>A part this procedure no longer uses</option>{/if}
      </select>
    </label>
    {#if v.kind.type === 'part' && !makeInputs.length}<p class="small muted">Add what this procedure makes or uses in Parts (top of the page) first.</p>{/if}
    {#if v.kind.type === 'part' && !v.input && makeInputs.length}<p class="field-error">Choose which part this check picks stock for.</p>{/if}
  {/if}
  {#if num}
    <fieldset class="vrow-number">
      <legend class="small muted">Range and unit <span class="tag tag-muted">all optional</span></legend>
      {#each ['min', 'target', 'max'] as const as b (b)}
        <div class="bound" class:off={!isOn(b)}>
          <label class="row bound-toggle">
            <input type="checkbox" checked={isOn(b)} disabled={!editable} onchange={(e) => toggle(b, (e.currentTarget as HTMLInputElement).checked)} />
            {boundLabel[b]}
          </label>
          <input
            bind:this={inputs[b]}
            inputmode="decimal"
            aria-label={`${boundLabel[b]} for ${name}`}
            value={num[b] ?? ''}
            placeholder={isOn(b) ? '0' : 'none'}
            readonly={!editable}
            disabled={!isOn(b)}
            class:invalid={bad(num[b]) || (b !== 'target' && minAboveMax)}
            onchange={(e) => decimalField(b, e)}
          />
        </div>
      {/each}
      <div class="bound">
        <label class="bound-toggle" for={`unit-${v.id}`}>Unit</label>
        <input
          id={`unit-${v.id}`}
          class="unit-input"
          value={num.unit ?? ''}
          readonly={!editable}
          maxlength="32"
          placeholder="(units)"
          onchange={(e) => set('unit', (e.currentTarget as HTMLInputElement).value.trim() || null)}
        />
      </div>
    </fieldset>
    {#if minAboveMax}<p class="field-error">Min is above max.</p>{/if}
    {#if bad(num.min) || bad(num.max) || bad(num.target)}<p class="field-error">Use plain numbers like 1.5 or -2.</p>{/if}
  {/if}
</li>
