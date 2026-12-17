<script lang="ts" module>
  export type Row = { item_id: string; qty: string; to: string };
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import CutDrawing from '../inventory/CutDrawing.svelte';
  import { blankText, sizeShort, type Cut } from '../inventory/raw';
  import { rawCuts } from '../core';
  import { resolveCode } from '../inventory/api';
  import { codeFrom } from '../scan/code';
  import ScanView from '../scan/ScanView.svelte';
  import type { MakePlan } from './api';

  // MAKE-07/11: the stock picked for a run's inputs, pre-filled by the server (part checks, linked
  // numbers, then earliest-expiry-first; raw pieces by fewest cuts). Used when the stock is taken at
  // the start and when the run is completed; `shown` picks which inputs this screen asks for.
  let {
    plan,
    rows = $bindable(),
    shown,
    heading,
    headingId,
    note = '',
  }: { plan: MakePlan; rows: Row[][]; shown: (k: number) => boolean; heading: string; headingId: string; note?: string } = $props();

  const sum = (rs: Row[]) => rs.reduce((t, r) => t + (Number(r.qty) || 0), 0);
  const blanks = (n: string | number) => (Number(n) === 1 ? 'blank' : 'blanks');
  // RAW-10: a piece already the blank's size is preferred; the rest say how many cuts each blank takes.
  const cutsText = (n: number | null | undefined) => (n === 0 ? 'preferred' : n == null ? '' : `${n} ${n === 1 ? 'cut' : 'cuts'}`);

  // RAW-10: the first cut from each picked piece, drawn (red: the blank, green: what's left).
  let drawings = $state<Record<string, Cut | null>>({});
  $effect(() => {
    plan.inputs.forEach((i, k) => {
      const b = i.blank;
      if (!b) return;
      for (const r of rows[k] ?? []) {
        const key = `${k}:${r.item_id}`;
        const c = plan.picks[k]?.candidates.find((x) => x.item_id === r.item_id);
        if (!c?.size || key in untrack(() => drawings)) continue;
        drawings[key] = null;
        rawCuts(c.size, b, plan.picks[k]?.kerf ?? '3.175')
          .then((x) => (drawings[key] = x.cuts[0] ?? null))
          .catch(() => {});
      }
    });
  });
  const label = (k: number, id: string) => plan.picks[k]?.candidates.find((c) => c.item_id === id)?.label ?? 'Stock item';
  const locName = (id: string) => plan.locations.find((l) => l.id === id)?.path.join(' › ') ?? 'Storage';

  function addRow(k: number) {
    const c = plan.picks[k]?.candidates.find((x) => !rows[k]!.some((r) => r.item_id === x.item_id));
    if (c) rows[k] = [...rows[k]!, { item_id: c.item_id, qty: plan.picks[k]!.tracking === 'serial' ? '1' : '', to: 'root' }];
  }

  // MAKE-04: scan a stock label to put exactly that item on the input it's one of the candidates
  // for, with as much as is still to pick (for raw material, in blanks).
  let scanning = $state(false);
  let scanNote = $state('');
  async function scanned(text: string) {
    scanning = false;
    scanNote = '';
    const c = codeFrom(text);
    if (!c) return void (scanNote = 'That’s not one of our stock labels.');
    let id: string;
    try {
      const r = await resolveCode(c);
      if (r.kind === 'run') return void (scanNote = 'That label is for something a run hasn’t made yet.');
      if (r.kind !== 'item') return void (scanNote = 'That’s not a stock item label.');
      id = r.id;
    } catch {
      return void (scanNote = 'That label isn’t in this workspace.');
    }
    const k = plan.inputs.findIndex((_, x) => shown(x) && plan.picks[x]?.candidates.some((cd) => cd.item_id === id));
    if (k < 0) return void (scanNote = 'That item isn’t one this run can use (another part, not enough left, too small, or reserved).');
    const i = plan.inputs[k]!;
    const cand = plan.picks[k]!.candidates.find((cd) => cd.item_id === id)!;
    const rs = rows[k]!;
    if (rs.some((r) => r.item_id === id)) return void (scanNote = `${cand.label} is already picked for ${i.name}.`);
    const left = Math.max(0, Number(i.remaining) - sum(rs));
    const qty = plan.picks[k]!.tracking === 'serial' ? '1' : String(Math.max(1, Math.min(left || Number(cand.qty), Number(cand.qty))));
    const empty = rs.findIndex((r) => !r.item_id);
    rows[k] = empty >= 0 ? rs.map((r, x) => (x === empty ? { ...r, item_id: id, qty } : r)) : [...rs, { item_id: id, qty, to: 'root' }];
    scanNote = `${cand.label} added to ${i.name}.`;
  }
</script>

<section class="stack-tight" aria-labelledby={headingId}>
  <div class="row wrap">
    <h3 id={headingId} class="grow">{heading}</h3>
    <button type="button" class="button small" onclick={() => ((scanning = !scanning), (scanNote = ''))}>{scanning ? 'Stop scanning' : 'Scan a label'}</button>
  </div>
  {#if note}<p class="small muted">{note}</p>{/if}
  {#if scanning}<ScanView onscan={scanned} prompt="Point the camera at the label of a stock item this run uses." />{/if}
  {#if scanNote}<p class="small" role="status" data-testid="cm-scan-note">{scanNote}</p>{/if}
  {#each plan.inputs as i, k (i.key)}
    {#if shown(k)}
      {@const serial = plan.picks[k]?.tracking === 'serial'}
      {@const total = sum(rows[k] ?? [])}
      {@const unit = i.blank ? blanks(i.remaining) : (i.unit ?? '')}
      <fieldset class="card stack-tight" data-testid="pick-input">
        <legend>
          {i.mode === 'install' ? 'Installs' : i.mode === 'uninstall' ? 'Removes' : ''}
          {i.name} <span class="small muted">{i.qty} {i.blank ? blanks(i.qty) : (i.unit ?? '')} needed{i.via_mix ? ` · in ${i.via_mix}` : ''}{plan.picks[k]?.source === 'check' ? ' · from the part check' : plan.picks[k]?.source === 'number' ? ' · from the measured amount' : ''}</span>
        </legend>
        {#if i.taken.length}
          <p class="small" data-testid="taken">
            ✓ Taken at the start: {i.taken.map((t) => `${t.label || 'untracked'}${i.blank ? '' : ` × ${t.qty}`}`).join(', ')} ({i.taken_qty} {i.blank ? blanks(i.taken_qty) : (i.unit ?? '')}).
            {#if Number(i.remaining) > 0}Still to pick: {i.remaining} {unit}.{/if}
          </p>
        {/if}
        {#if i.blank && Number(i.remaining) > 0}
          <p class="small" data-testid="cm-blank">
            Blank {blankText(i.blank)}{Number(i.have_preferred) > 0 ? ` · ${i.have_preferred} of ${i.have} from pieces already this size` : ''}. Pieces already this size come first, then those needing the fewest cuts (per blank); offcuts get their own number.
          </p>
        {/if}
        {#each rows[k] ?? [] as r, j (j)}
          <div class="row wrap">
            <label class="grow">
              <span class="sr-only">Stock item for {i.name}</span>
              <select bind:value={r.item_id}>
                <option value="">—</option>
                {#each plan.picks[k]?.candidates ?? [] as c (c.item_id)}<option value={c.item_id}>{c.label}{c.name ? ` · ${c.name}` : ''} · {#if i.blank && c.size}{sizeShort(c.size)}{Number(c.pieces) > 1 ? ` × ${c.pieces}` : ''} · {c.exact === false ? '~' : ''}{c.qty} {blanks(c.qty)}{c.cuts != null ? ` · ${cutsText(c.cuts)}` : ''}{:else}{c.qty} {i.unit ?? ''}{/if}{c.location ? ` · ${c.location.join(' › ')}` : ''}</option>{/each}
                {#if r.item_id && !(plan.picks[k]?.candidates ?? []).some((c) => c.item_id === r.item_id)}<option value={r.item_id}>{label(k, r.item_id)}</option>{/if}
              </select>
            </label>
            {#if i.blank}<label class="small">Blanks <input class="short" inputmode="numeric" bind:value={r.qty} aria-label={`Blanks cut from this piece of ${i.name}`} /></label>
            {:else if !serial}<label><span class="sr-only">How much of {i.name}</span><input class="short" inputmode="decimal" bind:value={r.qty} /></label>{/if}
            {#if i.mode === 'uninstall'}
              <label>
                <span class="sr-only">Put the removed {i.name} in</span>
                <select bind:value={r.to}>{#each plan.locations as l (l.id)}<option value={l.id}>{l.path.join(' › ')}</option>{/each}</select>
              </label>
            {/if}
            <button type="button" class="button icon" aria-label={`Remove this ${i.name} line`} onclick={() => (rows[k] = rows[k]!.filter((_, x) => x !== j))}>✕</button>
          </div>
          {@const piece = i.blank ? plan.picks[k]?.candidates.find((c) => c.item_id === r.item_id) : undefined}
          {@const cut = drawings[`${k}:${r.item_id}`]}
          {#if piece?.size && cut}<CutDrawing piece={piece.size} {cut} kerf={plan.picks[k]?.kerf ?? '3.175'} />{/if}
        {/each}
        <div class="row wrap small">
          {#if (plan.picks[k]?.candidates.length ?? 0) > (rows[k]?.length ?? 0)}<button type="button" class="button small" onclick={() => addRow(k)}>+ Another</button>{/if}
          {#if !serial && (Number(i.remaining) > 0 || total > 0)}
            <span class:muted={total === Number(i.remaining)} class:range-out={total !== Number(i.remaining)} data-testid="picked-of">Picked {total} of {i.remaining} {unit}</span>
          {/if}
          {#if i.short !== '0' && Number(i.remaining) > 0}<span class="range-out">Only {i.have} {i.blank ? `${blanks(i.have)} in the pieces that fit` : `${i.unit ?? ''} in stock`}</span>{/if}
          {#if i.mode === 'uninstall'}<span class="muted">Goes back to {locName(rows[k]?.[0]?.to ?? 'root')}</span>{/if}
        </div>
      </fieldset>
    {/if}
  {/each}
</section>
