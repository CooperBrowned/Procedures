<script lang="ts">
  import type * as Y from 'yjs';
  import { verificationTypeLabel, type VerificationDef, type VerificationType } from './content';
  import { deleteVerification, moveVerification, setVerificationField } from './doc';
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
  const name = $derived(v.label || `verification ${index + 1}`);

  const set = (field: string, value: string | number | boolean | null) => setVerificationField(doc, nodeId, v.id, field, value);
  const DECIMAL = /^[+-]?(\d+(\.\d*)?|\.\d+)$/;
  const num = $derived(v.kind.type === 'number' ? v.kind : null);
  const minAboveMax = $derived(!!num?.min && !!num?.max && DECIMAL.test(num.min) && DECIMAL.test(num.max) && Number(num.min) > Number(num.max));

  function decimalField(field: 'min' | 'max' | 'target', e: Event) {
    const value = (e.currentTarget as HTMLInputElement).value.trim();
    set(field, value === '' ? null : value);
  }

  const bad = (value: string | null) => !!value && !DECIMAL.test(value);
</script>

<li class="vrow" data-vid={v.id} aria-label={`Verification ${index + 1} of step ${number}: ${v.label || 'untitled'}`}>
  <div class="vrow-main">
    <label class="vrow-type">
      <span class="sr-only">Type</span>
      <select value={v.kind.type} disabled={!editable} onchange={(e) => set('type', (e.currentTarget as HTMLSelectElement).value as VerificationType)}>
        {#each Object.entries(verificationTypeLabel) as [value, label] (value)}<option {value}>{label}</option>{/each}
      </select>
    </label>
    <label class="grow">
      <span class="sr-only">{`Label for verification ${index + 1} of step ${number}`}</span>
      <input class="vrow-label" value={v.label} readonly={!editable} placeholder="What to record, e.g. Resistance" maxlength="200" oninput={(e) => set('label', (e.currentTarget as HTMLInputElement).value)} />
    </label>
    <label class="switch" title="Optional verifications don't block completing the step">
      <input type="checkbox" checked={v.optional} disabled={!editable} aria-label={`${name} is optional`} onchange={(e) => set('optional', (e.currentTarget as HTMLInputElement).checked)} />
      Optional
    </label>
    {#if editable}
      <div class="vrow-tools">
        <button class="button icon" aria-label={`Move ${name} up`} disabled={first} onclick={() => moveVerification(doc, nodeId, v.id, -1)}>↑</button>
        <button class="button icon" aria-label={`Move ${name} down`} disabled={last} onclick={() => moveVerification(doc, nodeId, v.id, 1)}>↓</button>
        <button class="button icon" aria-label={`Remove ${name}`} onclick={() => undoable(`Removed ${name}`, () => deleteVerification(doc, nodeId, v.id))}>✕</button>
      </div>
    {/if}
  </div>
  {#if num}
    <div class="vrow-number">
      <label>
        Min
        <input inputmode="decimal" aria-label="Minimum" value={num.min ?? ''} readonly={!editable} class:invalid={bad(num.min) || minAboveMax} onchange={(e) => decimalField('min', e)} />
      </label>
      <label>
        Max
        <input inputmode="decimal" aria-label="Maximum" value={num.max ?? ''} readonly={!editable} class:invalid={bad(num.max) || minAboveMax} onchange={(e) => decimalField('max', e)} />
      </label>
      <label>
        Unit
        <input aria-label="Unit" value={num.unit ?? ''} readonly={!editable} maxlength="32" placeholder="Ω" onchange={(e) => set('unit', (e.currentTarget as HTMLInputElement).value.trim() || null)} />
      </label>
      <label>
        Target
        <input inputmode="decimal" aria-label="Target" value={num.target ?? ''} readonly={!editable} class:invalid={bad(num.target)} onchange={(e) => decimalField('target', e)} />
      </label>
      <label>
        Decimals
        <input aria-label="Decimal places"
          type="number"
          min="0"
          max="12"
          value={num.decimals ?? ''}
          readonly={!editable}
          onchange={(e) => {
            const raw = (e.currentTarget as HTMLInputElement).value;
            set('decimals', raw === '' ? null : Math.max(0, Math.min(12, Math.round(Number(raw)))));
          }}
        />
      </label>
    </div>
    {#if minAboveMax}<p class="field-error">Min is above max.</p>{/if}
    {#if bad(num.min) || bad(num.max) || bad(num.target)}<p class="field-error">Use plain numbers like 1.5 or -2.</p>{/if}
  {/if}
</li>
