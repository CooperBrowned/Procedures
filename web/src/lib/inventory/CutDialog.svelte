<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { connection } from '../connection.svelte';
  import { rawCuts } from '../core';
  import LabelDialog from '../labels/LabelDialog.svelte';
  import { router } from '../router.svelte';
  import { inventory, itemName, type ItemView, type StockItem } from './api';
  import CutDrawing from './CutDrawing.svelte';
  import { blankFrom, blankText, DEFAULT_KERF_MM, fmtLen, labelDetail, labelExtra, pieceCode, sizeText, type Cut } from './raw';
  import { recentReasons, useReason } from './remember';
  import SizeFields from './SizeFields.svelte';

  // RAW-05/06: cut a blank from one piece of raw material. The drawing shows the cut before it's
  // made (the core's own geometry, the same the server uses), with the other places it could go.
  // What's left stays this item when it was the only piece; from a lot of several identical pieces
  // it becomes a new piece of the lot (LT3-1) with its own label (RAW-07).
  let { open = $bindable(false), workspaceId, view, kerf, ondone }: { open: boolean; workspaceId: string; view: ItemView; kerf: string | null; ondone: (items: StockItem[]) => void } = $props();

  const it = $derived(view.item);
  const shape = $derived(view.part?.shape ?? it.size?.shape ?? 'block');
  const k = $derived(kerf ?? DEFAULT_KERF_MM);
  let blankMm = $state<Record<string, string | null>>({});
  let cuts = $state<Cut[]>([]);
  let fitsN = $state(0);
  let exact = $state(true);
  let choice = $state(0);
  let reason = $state('');
  let scrapRest = $state(false);
  let error = $state('');
  let busy = $state(false);
  let reasons = $state<string[]>([]);
  let resets = $state(0);
  let done = $state<{ items: StockItem[]; offcut: StockItem | null; self: StockItem | null } | null>(null);
  let labelOpen = $state(false);

  $effect(() => {
    if (open)
      untrack(() => {
        reason = error = '';
        scrapRest = false;
        cuts = [];
        choice = 0;
        done = null;
        reasons = recentReasons(workspaceId);
        resets++;
      });
  });

  const blank = $derived(blankFrom(shape, blankMm));
  // RAW-09: what has to match exactly is filled in from the piece (plate thickness, tube OD and wall).
  const exactDims = $derived.by((): Record<string, string> => {
    const s = it.size;
    if (s?.shape === 'plate') return { t: s.t };
    if (s?.shape === 'tube') return { od: s.od, wall: s.wall };
    return {};
  });
  // The preview follows the typed size.
  $effect(() => {
    const b = blank;
    const size = it.size;
    const kk = k;
    if (!b || !size) {
      cuts = [];
      return;
    }
    let stale = false;
    rawCuts(size, b, kk)
      .then((r) => {
        if (stale) return;
        cuts = r.cuts;
        fitsN = r.yield;
        exact = r.exact;
        choice = 0;
      })
      .catch((e) => !stale && ((cuts = []), (error = e instanceof Error ? e.message : String(e))));
    return () => (stale = true);
  });
  const cut = $derived(cuts[choice] ?? null);
  const several = $derived(Number(it.qty) > 1);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!blank || !cut) return;
    busy = true;
    error = '';
    try {
      const r = await inventory(workspaceId).stockOp(it.id, 'cut', { blank, at: cut.at, reason: reason.trim(), scrap_rest: scrapRest });
      useReason(workspaceId, reason);
      const offcut = r.items.find((x) => x.id !== it.id && x.size) ?? null;
      const self = r.items.find((x) => x.id === it.id) ?? null;
      done = { items: r.items, offcut, self };
      ondone(r.items);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
  const leftover = $derived(done ? (done.offcut ?? (done.self?.status === 'ok' || done.self?.status === 'damaged' ? done.self : null)) : null);
</script>

<Dialog bind:open title={done ? 'Cut' : `Cut: ${itemName(view)}`}>
  {#if done}
    <div class="stack" data-testid="cut-done">
      {#if leftover?.size}
        <p role="status">
          Cut. {done.offcut ? 'The offcut is a new piece,' : 'What’s left is still'} <strong class="mono">{pieceCode(leftover)}</strong>: {sizeText(leftover.size)}.
        </p>
        {#if done.offcut}<p class="small">It can’t go back in the bin with the others, so give it its own label.</p>{/if}
      {:else}
        <p role="status">Cut. Nothing usable is left of that piece.</p>
      {/if}
      <div class="row wrap dialog-actions">
        {#if leftover?.size}<button class="button" onclick={() => (labelOpen = true)}>Print label</button>{/if}
        {#if done.offcut}<button class="button" onclick={() => ((open = false), router.go(`/w/${workspaceId}/stock/${done!.offcut!.id}`))}>Open offcut</button>{/if}
        <button class="button primary" onclick={() => (open = false)}>Done</button>
      </div>
    </div>
  {:else if !it.size}
    <p>This item has no size, so it can’t be cut.</p>
    <div class="row dialog-actions"><button class="button" onclick={() => (open = false)}>Close</button></div>
  {:else}
    <form class="stack" onsubmit={submit}>
      <p class="small">
        {several ? `One of ${it.qty} pieces` : 'This piece'}: <strong>{sizeText(it.size)}</strong>. Kerf {fmtLen(k)}.
      </p>
      {#key resets}<SizeFields {shape} bind:values={blankMm} legend="Size to cut" initial={exactDims} />{/key}
      {#if blank && !cuts.length}
        <p class="error" role="alert">{blankText(blank)} doesn’t fit this piece.</p>
      {:else if cut}
        <CutDrawing piece={it.size} {cut} kerf={k} />
        <dl class="kv small">
          <dt>Used</dt><dd data-testid="cut-used">{blankText(blank!)}</dd>
          <dt>Left</dt>
          <dd data-testid="cut-rest">
            {#if cut.rest && !scrapRest}{sizeText(cut.rest)}{several ? ', a new piece with its own label' : ''}{:else if cut.rest}Thrown away{:else}Nothing usable{/if}
          </dd>
          {#if fitsN > 1}<dt>Fits</dt><dd>{exact ? '' : 'about '}{fitsN} of these from this piece</dd>{/if}
        </dl>
        {#if cuts.length > 1}
          <div class="row wrap">
            <span class="small muted grow">Cut {choice + 1} of {cuts.length}{choice === 0 ? ' (leaves the most usable)' : ''}</span>
            <button type="button" class="button small" onclick={() => (choice = (choice + 1) % cuts.length)}>Another way</button>
          </div>
        {/if}
        {#if cut.rest}<label class="row"><input type="checkbox" bind:checked={scrapRest} /> Throw away what’s left</label>{/if}
      {/if}
      <label>What it’s for <input bind:value={reason} maxlength="2000" required /></label>
      {#if reasons.length}
        <div class="pick-chips" role="group" aria-label="Recent reasons">
          {#each reasons as r (r)}<button type="button" class="pick-chip" aria-pressed={reason === r} onclick={() => (reason = r)}>{r}</button>{/each}
        </div>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button primary" disabled={!connection.online || busy || !cut}>{connection.online ? 'Cut' : 'Needs a connection'}</button>
      </div>
    </form>
  {/if}
</Dialog>

{#if done && leftover?.size}
  <LabelDialog
    bind:open={labelOpen}
    {workspaceId}
    title={`Label: ${view.part?.name ?? 'Part'} ${pieceCode(leftover) ?? ''}`}
    records={[{ kind: 'item', id: leftover.id, ipn: view.ipn, name: view.part?.name ?? 'Part', code: pieceCode(leftover), extra: labelExtra(leftover), detail: labelDetail(leftover) }]}
  />
{/if}
