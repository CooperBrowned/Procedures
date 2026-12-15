<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { connection } from '../connection.svelte';
  import { rawCuts } from '../core';
  import LabelDialog from '../labels/LabelDialog.svelte';
  import { router } from '../router.svelte';
  import { inventory, itemName, type ItemView, type StockItem } from './api';
  import CutDrawing from './CutDrawing.svelte';
  import { blankFrom, blankText, DEFAULT_KERF_MM, fmtLen, fmtLenShort, labelDetail, labelFields, pieceCode, sizeText, type Blank, type Cut } from './raw';
  import { recentReasons, useReason } from './remember';
  import SizeFields from './SizeFields.svelte';
  import RunPick, { type ForRun } from './RunPick.svelte';
  import { runsApi } from '../run/api';
  import { uuidv7 } from '../ids';

  // RAW-05/06: cut a piece off one piece of raw material and use it. Bar, rod and tube are cut
  // across, so it's one length (a block: across the side picked, the longest to start with), and
  // what comes off keeps the whole cross-section, as off the saw; plate and sheet give a rectangle
  // at a corner. The drawing shows the cut before it's made (the core's own geometry, the same the
  // server uses). What's left stays this item when it was the only piece; from a lot of several
  // identical pieces it becomes a new piece of the lot (LT3-1), which then opens for its label (RAW-07).
  // RAW-14: or keep the piece cut off too, two pieces from one; the new one opens for its label.
  let {
    open = $bindable(false),
    workspaceId,
    view,
    kerf,
    ondone,
  }: {
    open: boolean;
    workspaceId: string;
    view: ItemView;
    kerf: string | null;
    ondone: (items: StockItem[], made: { kept: StockItem | null; offcut: StockItem | null }) => void;
  } = $props();

  const it = $derived(view.item);
  const shape = $derived(view.part?.shape ?? it.size?.shape ?? 'block');
  const k = $derived(kerf ?? DEFAULT_KERF_MM);
  let blankMm = $state<Record<string, string | null>>({});
  const across = $derived(shape === 'block' || shape === 'round' || shape === 'tube');
  // A block's sides, and which one the cut goes across.
  const sides = $derived(it.size?.shape === 'block' ? [it.size.l, it.size.w, it.size.h] : []);
  let axis = $state(0);
  const LENGTH = [{ key: 'l', label: 'Length to cut off' }];
  let cuts = $state<Cut[]>([]);
  let fitsN = $state(0);
  let exact = $state(true);
  let choice = $state(0);
  let reason = $state('');
  let scrapRest = $state(false);
  // RAW-05/14, MAKE-12: what the piece cut off is for, chosen every time (nothing to start with,
  // so a run's blank isn't cut as a plain use by habit): used, used in a run, or kept.
  let purpose = $state<'use' | 'run' | 'keep' | null>(null);
  const keep = $derived(purpose === 'keep');
  // MAKE-12: cutting the run's own blanks for an open run that uses this material.
  let forRun = $state<ForRun | null>(null);
  let runBlanks = $state('1');
  const runBlank = $derived(forRun?.blank ?? null);
  $effect(() => {
    if (forRun) untrack(() => (runBlanks = String(Math.max(1, Number(forRun!.remaining) || 1))));
  });
  let error = $state('');
  let busy = $state(false);
  let reasons = $state<string[]>([]);
  let resets = $state(0);
  let done = $state<{ items: StockItem[]; offcut: StockItem | null; self: StockItem | null; run?: string } | null>(null);
  let labelOpen = $state(false);
  let planning = $state(false);

  $effect(() => {
    if (open)
      untrack(() => {
        reason = error = '';
        scrapRest = false;
        purpose = null;
        forRun = null;
        cuts = [];
        choice = 0;
        done = null;
        reasons = recentReasons(workspaceId);
        axis = sides.length ? sides.indexOf(sides.reduce((a, b) => (Number(b) > Number(a) ? b : a))) : 0;
        resets++;
      });
  });

  const blank = $derived.by((): Blank | null => {
    if (runBlank) return runBlank;
    const s = it.size;
    const len = blankMm.l;
    if (!across || !s) return blankFrom(shape, blankMm);
    if (!len) return null;
    if (s.shape === 'round') return { shape: 'round', l: len, d: s.d };
    if (s.shape === 'tube') return { shape: 'tube', l: len, od: s.od, wall: s.wall };
    if (s.shape === 'block') {
      const d = [s.l, s.w, s.h];
      d[axis] = len;
      return { shape: 'block', l: d[0]!, w: d[1]!, h: d[2]! };
    }
    return null;
  });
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
    // Until the cuts are back, nothing is said about whether it fits.
    planning = true;
    rawCuts(size, b, kk)
      .then((r) => {
        if (stale) return;
        planning = false;
        cuts = r.cuts;
        fitsN = r.yield;
        exact = r.exact;
        choice = 0;
      })
      .catch((e) => !stale && ((planning = false), (cuts = []), (error = e instanceof Error ? e.message : String(e))));
    return () => (stale = true);
  });
  // A block is cut across the side picked; plate and sheet offer the other corners.
  const offered = $derived(shape === 'block' && !runBlank ? cuts.filter((c) => c.at.at === 'axis' && c.at.axis === axis) : cuts);
  const cut = $derived(offered[choice] ?? null);
  const several = $derived(Number(it.qty) > 1);

  function choose(p: 'use' | 'run' | 'keep') {
    purpose = p;
    if (p !== 'run') forRun = null;
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!blank || !cut || !purpose) return;
    busy = true;
    error = '';
    try {
      if (forRun) {
        // Taken for the run: its blanks, cut where the run would cut them.
        const n = Number(runBlanks);
        if (!Number.isInteger(n) || n < 1) throw new Error('Give a whole number of blanks.');
        const r = await runsApi.take(forRun.runId, uuidv7(), [{ key: forRun.key, picks: [{ item_id: it.id, qty: String(n) }] }]);
        const offId = r.offcuts.find((x) => x !== it.id);
        const offcut = offId ? (await inventory(workspaceId).item(offId)).item : null;
        if (offcut) open = false;
        else done = { items: [], offcut: null, self: (await inventory(workspaceId).item(it.id)).item, run: forRun.title };
        ondone([], { kept: null, offcut });
        return;
      }
      const kept_ = keep;
      const r = await inventory(workspaceId).stockOp(it.id, 'cut', {
        blank,
        at: cut.at,
        reason: kept_ ? undefined : reason.trim(),
        scrap_rest: !kept_ && scrapRest,
        keep: kept_,
      });
      if (!kept_) useReason(workspaceId, reason);
      // New pieces: what's left of one of several (LT3-1), and the one kept, numbered after it.
      const fresh = r.items.filter((x) => x.id !== it.id && x.size).sort((a, b) => (a.piece ?? 0) - (b.piece ?? 0));
      const kept = kept_ ? (fresh.at(-1) ?? null) : null;
      const offcut = fresh.find((x) => x !== kept) ?? null;
      const self = r.items.find((x) => x.id === it.id) ?? null;
      done = { items: r.items, offcut, self };
      // A new piece opens straight away, with a nudge to label it.
      if (kept || (offcut && !scrapRest)) open = false;
      ondone(r.items, { kept, offcut: scrapRest ? null : offcut });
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
          {done.run ? `Cut, and the blank taken for ${done.run}.` : 'Cut, and the piece cut off used.'} {done.offcut ? 'The offcut is a new piece,' : 'What’s left is still'} <strong class="mono">{pieceCode(leftover)}</strong>: {sizeText(leftover.size)}.
        </p>
        {#if done.offcut}<p class="small">It can’t go back in the bin with the others, so give it its own label.</p>{/if}
      {:else}
        <p role="status">Cut, and the piece cut off used. Nothing usable is left of that piece.</p>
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
      <div class="seg" role="group" aria-label="The piece cut off">
        <button type="button" class="seg-btn" aria-pressed={purpose === 'use'} onclick={() => choose('use')}>Use it</button>
        <button type="button" class="seg-btn" aria-pressed={purpose === 'run'} onclick={() => choose('run')}>Use it in a run</button>
        <button type="button" class="seg-btn" aria-pressed={purpose === 'keep'} onclick={() => choose('keep')}>Keep both pieces</button>
      </div>
      <p class="small muted" data-testid="cut-what">
        {#if keep}Cut in two: both pieces stay in stock, and the one cut off gets its own label.
        {:else if purpose === 'use'}The piece you cut off is used up, for what you say it’s for. What’s left stays in stock{several ? ', as a new piece with its own label' : ''}.
        {:else if purpose === 'run'}Taken for an open run that uses this, cut to the run’s blank: no reason needed. What’s left stays in stock.
        {:else}Choose what happens to the piece you cut off. For a run’s blanks, choose <strong>Use it in a run</strong>.{/if}
      </p>
      {#if purpose === 'run'}<RunPick {workspaceId} partId={view.part?.id ?? it.part_id} bind:value={forRun} />{/if}
      {#if forRun && runBlank}
        <p class="small" data-testid="run-blank">The run’s blank: <strong>{blankText(runBlank)}</strong>, used by the run.</p>
        <label>Blanks to cut <input class="short" inputmode="numeric" bind:value={runBlanks} required /></label>
      {:else}
      {#if sides.length}
        <div class="stack-tight">
          <span class="small muted" id="cut-across">Cut across</span>
          <div class="seg wrap" role="group" aria-labelledby="cut-across">
            {#each sides as s, i (i)}
              <button type="button" class="seg-btn" aria-pressed={axis === i} onclick={() => ((axis = i), (choice = 0))}>the {fmtLenShort(s)} side</button>
            {/each}
          </div>
        </div>
      {/if}
      {#key resets}<SizeFields {shape} bind:values={blankMm} legend={across ? 'Cut off' : 'Size to cut'} initial={exactDims} only={across ? LENGTH : undefined} />{/key}
      {/if}
      {#if blank && !offered.length && !planning}
        <p class="error" role="alert">{across ? 'That’s longer than the piece.' : `${blankText(blank)} doesn’t fit this piece.`}</p>
      {:else if cut}
        <CutDrawing piece={it.size} {cut} kerf={k} />
        <dl class="kv small">
          <dt>{keep ? 'Cut off and kept' : 'Cut off and used'}</dt><dd data-testid="cut-used">{sizeText(cut.used)}{keep ? ', a new piece with its own label' : ''}</dd>
          <dt>Left</dt>
          <dd data-testid="cut-rest">
            {#if cut.rest && !scrapRest}{sizeText(cut.rest)}{several ? ', a new piece with its own label' : ''}{:else if cut.rest}Thrown away{:else}Nothing usable{/if}
          </dd>
          {#if fitsN > 1}<dt>Fits</dt><dd>{exact ? '' : 'about '}{fitsN} of these from this piece</dd>{/if}
        </dl>
        {#if offered.length > 1}
          <div class="row wrap">
            <span class="small muted grow">Cut {choice + 1} of {offered.length}{choice === 0 ? ' (leaves the most usable)' : ''}</span>
            <button type="button" class="button small" onclick={() => (choice = (choice + 1) % offered.length)}>Another way</button>
          </div>
        {/if}
        {#if cut.rest && purpose === 'use'}<label class="row"><input type="checkbox" bind:checked={scrapRest} /> Throw away what’s left</label>{/if}
      {/if}
      {#if purpose === 'use'}
        <label>What it’s for <input bind:value={reason} maxlength="2000" required /></label>
      {/if}
      {#if reasons.length && purpose === 'use'}
        <div class="pick-chips" role="group" aria-label="Recent reasons">
          {#each reasons as r (r)}<button type="button" class="pick-chip" aria-pressed={reason === r} onclick={() => (reason = r)}>{r}</button>{/each}
        </div>
      {/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button primary" disabled={!connection.online || busy || !cut || !purpose || (purpose === 'run' && !forRun)}>{connection.online ? (purpose === 'run' ? 'Cut for the run' : keep ? 'Cut in two' : purpose === 'use' ? 'Cut and use' : 'Cut') : 'Needs a connection'}</button>
      </div>
    </form>
  {/if}
</Dialog>

{#if done && leftover?.size}
  <LabelDialog
    bind:open={labelOpen}
    {workspaceId}
    title={`Label: ${view.part?.name ?? 'Part'} ${pieceCode(leftover) ?? ''}`}
    records={[{ kind: 'item', id: leftover.id, ipn: view.ipn, name: view.part?.name ?? 'Part', code: pieceCode(leftover), ...labelFields(leftover), detail: labelDetail(leftover) }]}
  />
{/if}
