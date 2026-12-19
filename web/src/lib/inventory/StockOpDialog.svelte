<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { connection } from '../connection.svelte';
  import { amountText, hasContainers, inventory, itemName, type ItemView, type Location, type Revision, type StockItem, type StockOpName } from './api';
  import LocationSelect from './LocationSelect.svelte';
  import PartPicker from './PartPicker.svelte';
  import { recentLocations, recentReasons, useLocation, useReason } from './remember';
  import RunPick, { type ForRun } from './RunPick.svelte';
  import { runsApi } from '../run/api';
  import { uuidv7 } from '../ids';

  // STK-05: one operation on one stock item. The server checks everything again and refuses
  // anything that would go below zero (STK-06), with the shortfall.
  let {
    op = $bindable(null),
    workspaceId,
    view,
    locations,
    ondone,
  }: { op: StockOpName | 'scrap' | 'damaged' | 'ok' | null; workspaceId: string; view: ItemView & { installed_chain?: ItemView[] }; locations: Location[]; ondone: (items: StockItem[]) => void } = $props();

  let open = $state(false);
  let qty = $state('');
  let unit = $state('');
  let to = $state('');
  let reason = $state('');
  let parent = $state<{ id: string; label: string } | null>(null);
  let parents = $state<ItemView[]>([]);
  let error = $state('');
  // STK-18: the other locked revisions of its part it can be relabeled as.
  let revs = $state<Revision[]>([]);
  let toRev = $state('');
  let busy = $state(false);
  let recentLocs = $state<string[]>([]);
  let reasons = $state<string[]>([]);
  // MAKE-12: a use can be for an open run, which then counts it (no reason needed).
  let forRun = $state<ForRun | null>(null);
  // Chosen every time, nothing to start with, so a run's stock isn't used as a plain use by habit.
  let inRun = $state<boolean | null>(null);
  const askRun = $derived(op === 'use-up' && !!view.part);
  // One-tap reasons: the usual ones for a count, plus the last few typed here.
  const reasonChips = $derived([...new Set([...(op === 'adjust' ? ['Spot check', 'Cycle count'] : []), ...reasons])].slice(0, 5));

  const it = $derived(view.item);
  const serial = $derived(it.tracking === 'serial');
  const u = $derived(view.unit ?? 'ea');
  // RAW-05: a raw item's quantity is a count of whole pieces, so it's asked as how many.
  const raw = $derived(!!it.size);
  const pieces = (q: string) => `${q} piece${q === '1' ? '' : 's'}`;
  // RAW-18: a container (a liquid's, a flight-critical spool) can be counted by putting it on the
  // scale whole: the server takes off its empty weight, which can be set here if it has none.
  const container = $derived(!!view.part && hasContainers(view.part));
  const filament = $derived(view.part?.form === 'filament');
  let byWeight = $state(false);
  let gross = $state('');
  let grossUnit = $state('g');
  let tareIn = $state('');
  const MASS = ['g', 'kg', 'oz', 'lb'];
  const toG = (v: string, unit: string) => Number(v) * ({ g: 1, kg: 1000, oz: 28.349523125, lb: 453.59237 }[unit] ?? NaN);
  const tareG = $derived(it.tare ? Number(it.tare) : tareIn.trim() ? Number(tareIn) : null);
  const netG = $derived(gross.trim() && tareG !== null ? toG(gross, grossUnit) - tareG : null);
  const TITLES = { cut: 'Cut', move: 'Move', adjust: 'Count', split: 'Split', 'use-up': 'Use', install: 'Install', uninstall: 'Remove (uninstall)', 'used-up-in-run': 'Used up, not fitted', revision: 'Change revision', status: 'Change status', scrap: 'Scrap', damaged: 'Mark damaged', ok: 'Mark OK' } as const;

  $effect(() => {
    const o = op;
    untrack(() => {
      open = o !== null;
      if (o) {
        // A count starts empty, so the old number isn't typed over by accident (count-stock.md).
        qty = '';
        to = reason = error = '';
        forRun = null;
        inRun = null;
        // RAW-17: filament is counted and moved in spools; a use is usually grams.
        unit = filament && o !== 'use-up' ? 'spools' : u;
        byWeight = container && o === 'adjust' && !!it.tare;
        gross = tareIn = '';
        grossUnit = 'g';
        recentLocs = recentLocations(workspaceId);
        reasons = recentReasons(workspaceId);
        parent = null;
        parents = [];
        toRev = '';
        revs = [];
        if (o === 'revision' && view.part) {
          inventory(workspaceId)
            .part(view.part.id)
            .then((d) => (revs = d.part.revisions.filter((r) => r.locked && r.id !== it.revision_id)))
            .catch((e) => (error = e instanceof Error ? e.message : String(e)));
        }
      }
    });
  });
  $effect(() => {
    if (!open) op = null;
  });

  // Install: serial items of any part, found by the part picker then listed.
  async function pickParentPart(partId: string) {
    const all = await inventory(workspaceId).stock({ part: partId });
    parents = all.filter((v) => v.item.tracking === 'serial' && v.item.id !== it.id && (v.item.status === 'ok' || v.item.status === 'installed'));
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!op) return;
    busy = true;
    error = '';
    const api = inventory(workspaceId);
    try {
      const q = qty.trim() ? { qty: qty.trim(), unit: unit.trim() } : {};
      const r = reason.trim() || undefined;
      let res: { items: StockItem[] } = { items: [] };
      switch (op) {
        case 'move':
          res = await api.stockOp(it.id, 'move', { ...q, to_location_id: to });
          break;
        case 'adjust':
          if (byWeight) {
            if (!it.tare) {
              if (!tareIn.trim()) throw new Error(`Give the empty ${filament ? 'spool' : 'container'}’s weight, so it can be taken off.`);
              await api.setItemField(it.id, 'tare', tareIn.trim());
            }
            res = await api.stockOp(it.id, 'adjust', { gross: gross.trim(), gross_unit: grossUnit, reason: r });
            break;
          }
          res = await api.stockOp(it.id, op, { ...q, reason: r });
          break;
        case 'split':
          res = await api.stockOp(it.id, op, { ...q, reason: r });
          break;
        case 'use-up':
          if (forRun) {
            const canon = view.unit ?? '';
            if (unit.trim() && unit.trim() !== canon) throw new Error(`For a run, give it in ${canon || 'its own unit'}.`);
            await runsApi.take(forRun.runId, uuidv7(), [{ key: forRun.key, picks: [{ item_id: it.id, qty: serial ? '1' : qty.trim() }] }]);
            res = { items: [await api.item(it.id).then((v) => v.item)] };
            break;
          }
          res = await api.stockOp(it.id, 'use-up', { ...(serial ? {} : q), reason: r });
          break;
        case 'install':
          res = await api.stockOp(it.id, 'install', { parent_id: parent?.id });
          break;
        case 'uninstall':
          res = await api.stockOp(it.id, 'uninstall', { to_location_id: to });
          break;
        case 'revision':
          res = await api.stockOp(it.id, 'revision', { revision_id: toRev, reason: reason.trim() });
          break;
        case 'used-up-in-run':
          res = await api.stockOp(it.id, 'used-up-in-run', reason.trim() ? { reason: reason.trim() } : {});
          break;
        case 'scrap':
          res = await api.stockOp(it.id, 'status', { status: 'scrapped', reason: r });
          break;
        case 'damaged':
        case 'ok':
          res = await api.stockOp(it.id, 'status', { status: op, reason: r });
          break;
      }
      if (reason.trim()) useReason(workspaceId, reason);
      if (to && (op === 'move' || op === 'uninstall')) useLocation(workspaceId, to);
      open = false;
      ondone(res.items);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={op ? `${op === 'use-up' && raw ? 'Use whole' : TITLES[op]}: ${itemName(view)}` : ''}>
  {#if op}
    <form class="stack" onsubmit={submit}>
      {#if askRun}
        <div class="seg" role="group" aria-label="What it’s used for">
          <button type="button" class="seg-btn" aria-pressed={inRun === false} onclick={() => ((inRun = false), (forRun = null))}>Use it</button>
          <button type="button" class="seg-btn" aria-pressed={inRun === true} onclick={() => (inRun = true)}>Use it in a run</button>
        </div>
        {#if inRun === null}<p class="small muted">Choose one. For stock an open run needs, choose <strong>Use it in a run</strong>: it’s taken for that run, with no reason needed.</p>{/if}
        {#if inRun}<RunPick {workspaceId} partId={view.part!.id} bind:value={forRun} />{/if}
      {/if}
      {#if op === 'adjust' && container}
        <div class="seg" role="group" aria-label="How it’s counted">
          <button type="button" class="seg-btn" aria-pressed={!byWeight} onclick={() => (byWeight = false)}>Amount</button>
          <button type="button" class="seg-btn" aria-pressed={byWeight} onclick={() => (byWeight = true)} data-testid="by-weight">Weigh it</button>
        </div>
      {/if}
      {#if op === 'adjust' && byWeight}
        <div class="row">
          <label class="grow">Weight on the scale <input bind:value={gross} inputmode="decimal" required data-testid="gross" /></label>
          <label>Unit <select bind:value={grossUnit}>{#each MASS as m (m)}<option value={m}>{m}</option>{/each}</select></label>
        </div>
        {#if it.tare}
          <p class="small muted" data-testid="weigh-note">Less {it.tare} g for the empty {filament ? 'spool' : 'container'}{netG !== null && Number.isFinite(netG) ? `: ${netG < 0 ? 'less than empty' : amountText(String(Math.round(netG * 1000) / 1000), u, view.part)}` : ''}. The record says {amountText(it.qty, u, view.part)}.</p>
        {:else}
          <label>Empty {filament ? 'spool' : 'container'} weight (g) <input class="short" bind:value={tareIn} inputmode="decimal" required data-testid="tare-in" /></label>
          <p class="small muted">It has none yet: weigh one empty, or take it from the label. It’s kept for next time.</p>
        {/if}
      {/if}
      {#if (op === 'move' || op === 'split' || op === 'use-up' || (op === 'adjust' && !byWeight)) && !serial}
        <div class="row">
          <label class="grow">
            {#if raw}
              {op === 'adjust' ? 'Counted pieces' : op === 'move' ? 'How many (blank: all of them)' : op === 'split' ? 'How many to split off' : 'How many were used whole'}
            {:else}
              {op === 'adjust' ? 'Counted quantity' : op === 'move' ? 'How much (blank: all of it)' : op === 'split' ? 'How much to split off' : 'How much was used'}
            {/if}
            <input bind:value={qty} inputmode={raw ? 'numeric' : 'decimal'} required={op !== 'move'} />
          </label>
          <!-- Counted parts can be entered by weight (g) when the part has a unit mass; the server converts. -->
          <!-- Filled in, so it doesn't read as a box to fill: counted parts can switch to grams. -->
          {#if u === 'ea' && view.part?.form === 'count' && !it.size}
            <label>Unit <select bind:value={unit}><option value="ea">ea</option><option value="g">g (by weight)</option></select></label>
          {:else if u !== 'ea'}
            <label>Unit <input class="short" bind:value={unit} title={`${u}, or another unit of the same kind`} /></label>
          {/if}
        </div>
        <div class="row wrap">
          <p class="small muted grow">{#if raw}{op === 'adjust' ? 'The record says' : it.qty === '1' ? 'There’s' : 'There are'} {pieces(it.qty)} in this item.{:else}{op === 'adjust' ? 'The record says' : 'There’s'} {amountText(it.qty, u, view.part)} in this item.{/if}</p>
          {#if op === 'use-up' || op === 'move' || op === 'split'}
            <div class="pick-chips"><button type="button" class="pick-chip" aria-pressed={qty === it.qty && unit === u} onclick={() => ((qty = it.qty), (unit = u))}>{raw ? (it.qty === '1' ? 'The piece' : `All ${it.qty}`) : 'All of it'}</button></div>
          {/if}
        </div>
      {/if}
      {#if op === 'move' || op === 'uninstall'}
        <!-- No destination is preselected, so a careless tap can't move stock (move-stock.md). -->
        <LocationSelect {locations} bind:value={to} label={op === 'move' ? 'Move to' : 'Put it in'} exclude={op === 'move' && it.location_id ? [it.location_id] : []} recent={recentLocs} {workspaceId} />
      {/if}
      {#if op === 'install'}
        {#if parent}
          <p>Install into <strong>{parent.label}</strong> <button type="button" class="button small" onclick={() => (parent = null)}>Change</button></p>
        {:else}
          <PartPicker {workspaceId} label="What it goes into" onpick={(p) => pickParentPart(p.id)} />
          {#if parents.length}
            <ul class="list card">
              {#each parents as v (v.item.id)}
                <li><button type="button" class="picker-item" onclick={() => (parent = { id: v.item.id, label: itemName(v) })}>{itemName(v)} <span class="small muted">{v.location?.join(' › ') ?? 'installed'}</span></button></li>
              {/each}
            </ul>
          {/if}
        {/if}
        <p class="small muted">Installed items stay on record and can be removed later. Lot and untracked stock is used up instead.</p>
      {/if}
      {#if op === 'adjust' || (op === 'use-up' && !inRun) || op === 'scrap' || op === 'damaged'}
        <label>Reason{op === 'damaged' ? ' (optional)' : ' (what it was for)'} <input bind:value={reason} maxlength="2000" required={op !== 'damaged'} /></label>
        {#if reasonChips.length}
          <div class="pick-chips" role="group" aria-label="Recent reasons">
            {#each reasonChips as r (r)}<button type="button" class="pick-chip" aria-pressed={reason === r} onclick={() => (reason = r)}>{r}</button>{/each}
          </div>
        {/if}
      {/if}
      {#if op === 'revision'}
        <div class="notice small" role="note" data-testid="revision-warning">
          <strong>Only when nothing about it differs.</strong> {itemName(view)} will count as that revision everywhere: its label, its part number, the BOMs and runs that use that
          revision, and the build check. Do this when it was made to Rev {view.letter ?? '?'} but matches the other revision exactly (the design didn’t change, or the two are
          interchangeable). Its history keeps the change and your reason.
        </div>
        {#if revs.length}
          <label>Change to
            <select bind:value={toRev} required>
              <option value="" disabled>Choose a revision</option>
              {#each revs as r (r.id)}<option value={r.id}>Rev {r.letter} · {r.ipn}{r.superseded_by ? '' : ' (latest)'}</option>{/each}
            </select>
          </label>
          <label>Why it’s the same <input bind:value={reason} maxlength="2000" required placeholder="e.g. Rev C only changed its drawing notes" /></label>
        {:else if !error}
          <p class="small muted">Its part has no other locked revision to change to.</p>
        {/if}
      {/if}
      {#if op === 'used-up-in-run'}
        <p data-testid="used-up-note">The run that fitted it into {view.installed_chain?.[0] ? itemName(view.installed_chain[0]) : 'what it’s in'} used it up instead: it comes out of there and is used up in that run, so what the run made still traces back to it. This can’t be undone.</p>
        <label>Note (optional) <input bind:value={reason} maxlength="2000" /></label>
      {/if}
      {#if op === 'use-up'}<p class="small muted">Used up means gone into something for good. To put it inside an assembly where it can come out again, use Install.</p>{/if}
      {#if op === 'scrap'}<p class="small muted">Scrapped stock is kept on record but leaves its location for good.</p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button primary" disabled={!connection.online || busy || ((op === 'move' || op === 'uninstall') && !to) || (op === 'install' && !parent) || (op === 'revision' && (!toRev || !reason.trim())) || (askRun && (inRun === null || (inRun && !forRun)))}>{connection.online ? (op === 'use-up' && raw ? 'Use whole' : TITLES[op]) : 'Needs a connection'}</button>
      </div>
    </form>
  {/if}
</Dialog>
