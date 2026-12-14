<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import LabelDialog from '../labels/LabelDialog.svelte';
  import type { LabelRecord } from '../labels/layout';
  import { inventory, itemName, type ItemView } from '../inventory/api';
  import { labelDetail, labelExtra, pieceCode, sizeShort } from '../inventory/raw';
  import { navigate } from '../router.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import { uuidv7 } from '../ids';
  import { runsApi, type MakePlan } from './api';
  import StockPicks, { type Row } from './StockPicks.svelte';

  // MAKE-12: get a run's stock before starting: picked, cut and used now, so it's at the bench
  // and what's left of a cut piece can be labelled straight away. What's taken counts when the
  // run is completed; a cancelled run gives it back (MAKE-13).
  let {
    runId,
    workspaceId,
    plan,
    canAct,
    online,
    onchange,
  }: { runId: string; workspaceId: string; plan: MakePlan; canAct: boolean; online: boolean; onchange: () => void } = $props();

  const takeable = $derived(plan.inputs.map((i, k) => ({ i, k })).filter(({ i }) => i.takeable));
  const toGet = $derived(takeable.filter(({ i }) => Number(i.remaining) > 0));
  const got = $derived(takeable.filter(({ i }) => i.taken.length));
  const amount = (q: string, blank: boolean, unit: string | null) => (blank ? `${q} ${q === '1' ? 'blank' : 'blanks'}` : `${q}${unit && unit !== 'ea' ? ` ${unit}` : ''}`);

  let open = $state(false);
  let fresh = $state<MakePlan | null>(null);
  let rows = $state<Row[][]>([]);
  let busy = $state(false);
  let error = $state('');
  let takeId = '';
  async function start() {
    open = true;
    fresh = null;
    error = '';
    takeId = uuidv7();
    try {
      const p = await runsApi.make(runId);
      fresh = p;
      rows = p.inputs.map((i, k) => (i.takeable ? (p.picks[k]?.picks ?? []).map((x) => ({ item_id: x.item_id, qty: x.qty, to: 'root' })) : []));
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  const shown = (k: number) => !!fresh?.inputs[k]?.takeable && Number(fresh.inputs[k]!.remaining) > 0;

  // The pieces left after cutting, each needing a label with its new size.
  let offcuts = $state<ItemView[]>([]);
  let labels = $state<LabelRecord[]>([]);
  let labelsOpen = $state(false);

  async function take(e: SubmitEvent) {
    e.preventDefault();
    if (!fresh) return;
    busy = true;
    error = '';
    try {
      const inputs = fresh.inputs
        .map((i, k) => ({ key: i.key, picks: shown(k) ? rows[k]!.filter((r) => r.item_id && Number(r.qty) > 0).map((r) => ({ item_id: r.item_id, qty: r.qty.trim() })) : [] }))
        .filter((x) => x.picks.length);
      if (!inputs.length) {
        error = 'Pick the stock to take.';
        return;
      }
      const r = await runsApi.take(runId, takeId, inputs);
      open = false;
      feedback.toast('Stock taken for this run.');
      const api = inventory(workspaceId);
      const views: (ItemView | null)[] = await Promise.all(r.offcuts.map((id) => api.item(id).catch(() => null)));
      offcuts = views.filter((v): v is ItemView => !!v && v.item.status === 'ok');
      onchange();
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }

  function printOffcuts() {
    labels = offcuts.map((v) => ({
      kind: 'item' as const,
      id: v.item.id,
      ipn: v.ipn,
      name: v.part?.name ?? 'Part',
      code: pieceCode(v.item),
      extra: labelExtra(v.item, v.filed_code),
      detail: labelDetail(v.item),
    }));
    labelsOpen = true;
  }
</script>

{#if takeable.length}
  <div class="banner stack-tight" class:banner-warn={toGet.length > 0 && !got.length} role="status" aria-label="Stock for this run" data-testid="run-stock">
    {#if got.length}
      <p>
        ✓ Taken for this run:
        {#each got as { i }, n (i.key)}{n ? '; ' : ' '}<strong>{i.name}</strong> {amount(i.taken_qty, !!i.blank, i.unit)}{i.taken.some((t) => t.label) ? ` (${i.taken.map((t) => t.label).filter(Boolean).join(', ')})` : ''}{/each}.
      </p>
    {/if}
    {#if toGet.length}
      <div class="row wrap">
        <p class="grow">
          {got.length ? 'Still to get' : 'Get the stock before you start'}:
          {#each toGet as { i }, n (i.key)}{n ? ', ' : ' '}{amount(i.remaining, !!i.blank, i.unit)} of <strong>{i.name}</strong>{/each}.
        </p>
        {#if canAct}<button class="button small primary" disabled={!online} onclick={start}>{online ? 'Get stock' : 'Needs a connection'}</button>{/if}
      </div>
    {/if}
  </div>
{/if}

{#if offcuts.length}
  <div class="banner row wrap" role="status" data-testid="take-offcuts">
    <span class="grow">
      Cut from raw material, {offcuts.length === 1 ? 'one piece is' : `${offcuts.length} pieces are`} left:
      {#each offcuts as v, n (v.item.id)}{n ? ', ' : ' '}<a href={`/w/${workspaceId}/stock/${v.item.id}`} onclick={navigate}>{itemName(v)}{v.item.size ? ` (${sizeShort(v.item.size)})` : ''}</a>{/each}. Label {offcuts.length === 1 ? 'it' : 'them'} with the new size.
    </span>
    <button class="button small primary" onclick={printOffcuts}>Print label{offcuts.length === 1 ? '' : 's'}</button>
  </div>
  <LabelDialog bind:open={labelsOpen} {workspaceId} records={labels} title="Labels for the pieces left after cutting" />
{/if}

<Dialog bind:open title="Get stock for this run">
  {#if !fresh && !error}
    <p class="muted">Loading what this run uses…</p>
  {:else if fresh}
    <form class="stack complete-make" onsubmit={take}>
      <p class="small">Pick and cut what this run uses now. It’s taken from stock as used by this run; if the run is cancelled it can go back.</p>
      <StockPicks plan={fresh} bind:rows shown={(k) => shown(k)} heading="Take" headingId="take-head" />
      {#if fresh.inputs.some((i) => !i.takeable)}
        <p class="small muted">Parts fitted into it, and what goes into a recipe, are picked when the run is completed.</p>
      {/if}
      {#if error}<p class="field-error" role="alert">{error}</p>{/if}
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button primary" disabled={busy || !online}>{busy ? 'Taking…' : 'Take stock'}</button>
      </div>
    </form>
  {:else}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</Dialog>
