<script lang="ts">
  import type { VerificationDef } from '../editor/content';
  import type { MakePlan, VerificationState } from './api';
  import type { RunConnection } from './connection.svelte';
  import type { PartPick } from './events';
  import Dialog from '../components/Dialog.svelte';
  import { connection } from '../connection.svelte';
  import { resolveCode } from '../inventory/api';
  import { codeFrom } from '../scan/code';
  import ScanView from '../scan/ScanView.svelte';
  import { blankText } from '../inventory/raw';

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
  // RAW-10: raw material is picked in whole blanks of the input's size.
  const blank = $derived(input?.blank ?? null);
  const unitText = (n: string | number) => (blank ? (Number(n) === 1 ? 'blank' : 'blanks') : (input?.unit ?? ''));

  let choice = $state('');
  let code = $state('');
  let qty = $state('');
  let error = $state('');
  let scanning = $state(false);

  // MAKE-04 with a label in hand (build-parts-with-a-run.md): a scanned stock label picks that item
  // when it's one of the candidates; otherwise (offline, or a supplier's barcode) the text is kept
  // and the server matches it at completion. A serial item is one unit, so it's added at once.
  async function scanned(text: string) {
    scanning = false;
    error = '';
    choice = '';
    code = text.trim();
    const c = codeFrom(text);
    if (c && connection.online) {
      try {
        const r = await resolveCode(c);
        if (r.kind === 'item' && candidates.some((x) => x.item_id === r.id)) {
          choice = r.id;
          code = '';
        } else if (r.kind === 'item') {
          error = 'That stock item isn’t available for this part check.';
          code = '';
          return;
        } else {
          error = r.kind === 'run' ? 'That label is for something a run hasn’t made yet.' : 'That’s not a stock item label.';
          code = '';
          return;
        }
      } catch {
        // Keep the code; it's resolved at completion.
      }
    }
    if (serial) await add();
    // A piece: as many blanks as are still to pick, up to what it gives.
    else if (blank && choice && !qty) {
      const left = Math.max(0, Number(input?.qty ?? 0) - picks.reduce((t, p) => t + (Number(p.qty) || 0), 0));
      const gives = Number(candidates.find((x) => x.item_id === choice)?.qty ?? 0);
      qty = String(Math.max(1, Math.min(left || gives, gives || left)));
    }
  }

  const describe = (p: PartPick) => {
    const c = p.item_id ? candidates.find((x) => x.item_id === p.item_id) : null;
    return c ? `${c.label}${c.name ? ` · ${c.name}` : ''}` : p.code ? p.code.toUpperCase() : 'Stock item';
  };

  async function setPicks(next: PartPick[]) {
    await conn.submit({ type: 'verify.part_set', payload: { node_id: nodeId, verification_id: def.id, picks: next } });
  }

  async function add(e?: SubmitEvent) {
    e?.preventDefault();
    error = '';
    const q = serial ? '1' : qty.trim();
    if (blank ? !/^\d+$/.test(q) || Number(q) <= 0 : !/^\d*\.?\d+$/.test(q) || Number(q) <= 0) {
      error = blank ? 'How many blanks: a whole number, like 2.' : 'How much: a positive number, like 8 or 0.5.';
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
  <span class="vlabel">{label}{#if def.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
  {#if input}<span class="small muted" data-testid="part-check-plan">{input.name}, {input.qty} {unitText(input.qty)} planned{blank ? ` · blank ${blankText(blank)}` : ''}</span>{/if}
  {#if picks.length}
    <ul class="list">
      {#each picks as p, i (i)}
        <li class="row">
          <span class="grow">{describe(p)} <span class="small muted">× {p.qty} {unitText(p.qty)}</span></span>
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
              <option value={c.item_id}>{c.label}{c.name ? ` · ${c.name}` : ''} · {blank ? 'gives ' : ''}{c.qty} {unitText(c.qty)}{c.location ? ` · ${c.location.join(' › ')}` : ''}{c.expiry ? ` · use by ${c.expiry}` : ''}</option>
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
          <span class="sr-only">{blank ? 'How many blanks' : 'How much'}</span>
          <input class="short" bind:value={qty} inputmode={blank ? 'numeric' : 'decimal'} placeholder={blank ? 'blanks' : `qty${input?.unit ? ` (${input.unit})` : ''}`} />
        </label>
      {/if}
      <button class="button" type="button" onclick={() => (scanning = true)}>Scan</button>
      <button class="button" type="submit">Add</button>
    </form>
    <Dialog bind:open={scanning} title={`Scan: ${label}`}>
      {#if scanning}<ScanView onscan={scanned} prompt="Point the camera at the stock item’s label." />{/if}
    </Dialog>
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  {/if}
</div>
