<script lang="ts">
  import type { VerificationDef } from '../editor/content';
  import type { MakePlan, VerificationState } from './api';
  import type { RunConnection } from './connection.svelte';
  import type { PartPick } from './events';

  // MAKE-04: record which stock went in. Online it's picked from what's in stock; offline (or for
  // a label in hand) a scanned or typed serial or lot number is kept and resolved at completion.
  let {
    conn,
    nodeId,
    def,
    vs,
    disabled,
    plan,
  }: { conn: RunConnection; nodeId: string; def: VerificationDef; vs: VerificationState | undefined; disabled: boolean; plan: MakePlan | null } = $props();

  const label = $derived(def.label || 'Part used');
  const picks = $derived(vs?.parts ?? []);
  const index = $derived(plan ? plan.inputs.findIndex((i) => i.part_id === def.input) : -1);
  const input = $derived(index >= 0 ? plan!.inputs[index]! : null);
  const candidates = $derived(index >= 0 ? (plan!.picks[index]?.candidates ?? []) : []);
  const serial = $derived(input?.tracking === 'serial');

  let choice = $state('');
  let code = $state('');
  let qty = $state('');
  let error = $state('');

  const describe = (p: PartPick) => {
    const c = p.item_id ? candidates.find((x) => x.item_id === p.item_id) : null;
    return c ? c.label : p.code ? p.code.toUpperCase() : 'Stock item';
  };

  async function setPicks(next: PartPick[]) {
    await conn.submit({ type: 'verify.part_set', payload: { node_id: nodeId, verification_id: def.id, picks: next } });
  }

  async function add(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    const q = serial ? '1' : qty.trim();
    if (!/^\d*\.?\d+$/.test(q) || Number(q) <= 0) {
      error = 'How much: a positive number, like 8 or 0.5.';
      return;
    }
    const pick: PartPick | null = choice ? { item_id: choice, qty: q } : code.trim() ? { code: code.trim(), qty: q } : null;
    if (!pick) {
      error = candidates.length ? 'Choose the stock used, or type its serial or lot number.' : 'Type or scan its serial or lot number.';
      return;
    }
    await setPicks([...picks, pick]);
    choice = code = qty = '';
  }
</script>

<div class="stack-tight part-check">
  <span class="vlabel">{label}{#if input} <span class="small muted">· {input.name}, {input.qty} {input.unit ?? ''} planned</span>{/if}{#if def.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
  {#if picks.length}
    <ul class="list">
      {#each picks as p, i (i)}
        <li class="row">
          <span class="grow">{describe(p)} <span class="small muted">× {p.qty}{input?.unit ? ` ${input.unit}` : ''}</span></span>
          {#if !disabled}<button class="button icon" aria-label={`Remove ${describe(p)}`} onclick={() => setPicks(picks.filter((_, j) => j !== i))}>✕</button>{/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#if !disabled}
    <form class="row wrap" onsubmit={add}>
      {#if candidates.length}
        <label class="grow">
          <span class="sr-only">Stock used for {label}</span>
          <select bind:value={choice}>
            <option value="">Choose from stock…</option>
            {#each candidates as c (c.item_id)}
              <option value={c.item_id}>{c.label} · {c.qty} {input?.unit ?? ''}{c.location ? ` · ${c.location.join(' › ')}` : ''}{c.expiry ? ` · use by ${c.expiry}` : ''}</option>
            {/each}
          </select>
        </label>
      {/if}
      {#if !choice}
        <label class="grow">
          <span class="sr-only">Serial or lot number for {label}</span>
          <input bind:value={code} placeholder={candidates.length ? 'or type or scan a serial / lot number' : 'Type or scan a serial / lot number'} autocomplete="off" />
        </label>
      {/if}
      {#if !serial}
        <label>
          <span class="sr-only">How much</span>
          <input class="short" bind:value={qty} inputmode="decimal" placeholder={`qty${input?.unit ? ` (${input.unit})` : ''}`} />
        </label>
      {/if}
      <button class="button" type="submit">Add</button>
    </form>
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  {/if}
</div>
