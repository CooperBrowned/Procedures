<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import { runsApi, type MakeCompletion, type MakePlan } from './api';
  import type { RunConnection } from './connection.svelte';
  import { events as device } from './device';
  import { recentLocations, useLocation } from '../inventory/remember';
  import CutDrawing from '../inventory/CutDrawing.svelte';
  import { blankText, sizeShort, type Cut } from '../inventory/raw';
  import { rawCuts } from '../core';
  import { resolveCode } from '../inventory/api';
  import { codeFrom } from '../scan/code';
  import ScanView from '../scan/ScanView.svelte';

  // MAKE-07: the completion screen for a run that makes or uses parts. Everything is pre-filled
  // (part checks, linked numbers, then earliest-expiry-first); the server checks it all again and
  // posts the stock and completes the run together, or does neither (MAKE-08, INV-02).
  let {
    open = $bindable(false),
    conn,
    issues,
    workspaceId = null,
  }: { open: boolean; conn: RunConnection; issues: number; workspaceId?: string | null } = $props();

  let plan = $state<MakePlan | null>(null);
  let error = $state('');
  let busy = $state(false);
  type Row = { item_id: string; qty: string; to: string };
  let inputs = $state<Row[][]>([]);
  let outputs = $state<{ good: string; scrapped: string; reason: string; location: string }[]>([]);
  let waste = $state<string[]>([]);
  let installInto = $state('');
  // The completion event is made once per opening, so a retry after a lost reply is the same event.
  let event = $state<ReturnType<typeof device.make> | null>(null);

  $effect(() => {
    if (!open) return;
    untrack(async () => {
      plan = null;
      error = '';
      event = device.make(conn.runId, { type: 'run.completed', payload: {} });
      try {
        const p = await runsApi.make(conn.runId);
        plan = p;
        inputs = p.inputs.map((_, k) => (p.picks[k]?.picks ?? []).map((x) => ({ item_id: x.item_id, qty: x.qty, to: 'root' })));
        // What's made goes where stock last went on this device (remembered defaults).
        const last = workspaceId ? recentLocations(workspaceId).find((id) => p.locations.some((l) => l.id === id)) : undefined;
        outputs = p.outputs.map((o) => ({ good: o.qty, scrapped: '', reason: '', location: last ?? 'root' }));
        waste = p.mixes.map(() => '0');
        installInto = '';
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    });
  });

  const sum = (rows: Row[]) => rows.reduce((t, r) => t + (Number(r.qty) || 0), 0);
  const blanks = (n: string | number) => (Number(n) === 1 ? 'blank' : 'blanks');
  // RAW-10: a piece already the blank's size is preferred; the rest say how many cuts each blank takes.
  const cutsText = (n: number | null | undefined) => (n === 0 ? 'preferred' : n == null ? '' : `${n} ${n === 1 ? 'cut' : 'cuts'}`);

  // RAW-10: the first cut from each picked piece, drawn (red: the blank, green: what's left).
  let drawings = $state<Record<string, Cut | null>>({});
  $effect(() => {
    if (!plan) return;
    plan.inputs.forEach((i, k) => {
      const b = i.blank;
      if (!b) return;
      for (const r of inputs[k] ?? []) {
        const key = `${k}:${r.item_id}`;
        const c = plan!.picks[k]?.candidates.find((x) => x.item_id === r.item_id);
        if (!c?.size || key in untrack(() => drawings)) continue;
        drawings[key] = null;
        rawCuts(c.size, b, plan!.picks[k]?.kerf ?? '3.175')
          .then((x) => (drawings[key] = x.cuts[0] ?? null))
          .catch(() => {});
      }
    });
  });
  const label = (k: number, id: string) => plan?.picks[k]?.candidates.find((c) => c.item_id === id)?.label ?? 'Stock item';
  const locName = (id: string) => plan?.locations.find((l) => l.id === id)?.path.join(' › ') ?? 'Storage';

  function addRow(k: number) {
    const c = plan?.picks[k]?.candidates.find((x) => !inputs[k]!.some((r) => r.item_id === x.item_id));
    if (c) inputs[k] = [...inputs[k]!, { item_id: c.item_id, qty: plan!.picks[k]!.tracking === 'serial' ? '1' : '', to: 'root' }];
  }

  // MAKE-04 at completion: scan a stock label to put exactly that item on the input it's one of
  // the candidates for, with as much as is still to pick (for raw material, in blanks).
  let scanning = $state(false);
  let scanNote = $state('');
  async function scanned(text: string) {
    scanning = false;
    scanNote = '';
    const c = codeFrom(text);
    if (!c || !plan) return void (scanNote = 'That’s not one of our stock labels.');
    let id: string;
    try {
      const r = await resolveCode(c);
      if (r.kind !== 'item') return void (scanNote = 'That’s not a stock item label.');
      id = r.id;
    } catch {
      return void (scanNote = 'That label isn’t in this workspace.');
    }
    const k = plan.inputs.findIndex((_, x) => plan!.picks[x]?.candidates.some((cd) => cd.item_id === id));
    if (k < 0) return void (scanNote = 'That item isn’t one this run can use (another part, not enough left, too small, or reserved).');
    const i = plan.inputs[k]!;
    const cand = plan.picks[k]!.candidates.find((cd) => cd.item_id === id)!;
    const rows = inputs[k]!;
    if (rows.some((r) => r.item_id === id)) return void (scanNote = `${cand.label} is already picked for ${i.name}.`);
    const left = Math.max(0, Number(i.qty) - sum(rows));
    const qty = plan.picks[k]!.tracking === 'serial' ? '1' : String(Math.max(1, Math.min(left || Number(cand.qty), Number(cand.qty))));
    const empty = rows.findIndex((r) => !r.item_id);
    inputs[k] = empty >= 0 ? rows.map((r, x) => (x === empty ? { ...r, item_id: id, qty } : r)) : [...rows, { item_id: id, qty, to: 'root' }];
    scanNote = `${cand.label} added to ${i.name}.`;
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!plan || !event) return;
    if (!navigator.onLine) {
      error = 'Completing a run that makes or uses parts needs a connection.';
      return;
    }
    error = '';
    busy = true;
    const completion: MakeCompletion = {
      inputs: plan.inputs.map((i, k) => ({
        key: i.key,
        picks: inputs[k]!.filter((r) => r.item_id).map((r) => ({
          item_id: r.item_id,
          ...(plan!.picks[k]!.tracking === 'serial' ? {} : { qty: r.qty.trim() }),
          ...(i.mode === 'uninstall' ? { to_location_id: r.to } : {}),
        })),
      })),
      outputs: outputs.map((o, index) => ({
        index,
        good: o.good.trim() || '0',
        ...(o.scrapped.trim() && Number(o.scrapped) > 0 ? { scrapped: o.scrapped.trim(), reason: o.reason.trim() } : {}),
        location_id: o.location,
      })),
      ...(installInto ? { install_into: installInto } : {}),
      mixes: plan.mixes.map((m, k) => ({ part_id: m.part_id, waste: waste[k]?.trim() || '0' })),
    };
    try {
      const r = await runsApi.complete(conn.runId, event, completion);
      const status = r.results[0]?.status;
      if (status === 'accepted' || status === 'duplicate') {
        open = false;
        if (workspaceId) for (const o of outputs) useLocation(workspaceId, o.location);
        feedback.settle('Run completed. Stock updated.');
        await conn.load();
      } else error = r.results[0]?.reason ?? 'The run couldn’t be completed.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Complete this run">
  {#if !plan && !error}
    <p class="muted">Loading what this run used…</p>
  {:else if plan}
    <form class="stack complete-make" onsubmit={submit}>
      <p class="small">
        Check what was made and what was used. Completing updates stock and can’t be reopened{issues ? `. ${issues} issue${issues === 1 ? '' : 's'} will be recorded` : ''}.
      </p>
      {#if plan.problems.length}
        <ul class="stack-tight">{#each plan.problems as p (p)}<li class="field-error">{p}</li>{/each}</ul>
      {/if}

      {#if plan.outputs.length}
        <section class="stack-tight" aria-labelledby="cm-made">
          <h3 id="cm-made">Made</h3>
          {#each plan.outputs as o, k (k)}
            {@const next = plan.output_plan[k]?.next}
            <fieldset class="card stack-tight">
              <legend>{o.name} <span class="small muted">{o.qty} {o.unit ?? ''} planned{next ? ` · ${o.tracking === 'serial' ? 'serial' : 'lot'} from ${next}` : ''}</span></legend>
              <div class="row wrap">
                <label>Good <input class="short" inputmode="decimal" bind:value={outputs[k]!.good} /></label>
                <label>Scrapped <input class="short" inputmode="decimal" bind:value={outputs[k]!.scrapped} placeholder="0" /></label>
                <label class="grow">
                  Put in
                  <select bind:value={outputs[k]!.location}>
                    {#each plan.locations as l (l.id)}<option value={l.id}>{l.path.join(' › ')}</option>{/each}
                  </select>
                </label>
              </div>
              {#if Number(outputs[k]!.scrapped) > 0}
                <label>Why it was scrapped <input bind:value={outputs[k]!.reason} required maxlength="500" placeholder="e.g. Solder bridge on U3" /></label>
              {/if}
            </fieldset>
          {/each}
        </section>
      {/if}

      {#if plan.inputs.length}
        <section class="stack-tight" aria-labelledby="cm-used">
          <div class="row wrap">
            <h3 id="cm-used" class="grow">Used</h3>
            <button type="button" class="button small" onclick={() => ((scanning = !scanning), (scanNote = ''))}>{scanning ? 'Stop scanning' : 'Scan a label'}</button>
          </div>
          {#if scanning}<ScanView onscan={scanned} prompt="Point the camera at the label of a stock item this run used." />{/if}
          {#if scanNote}<p class="small" role="status" data-testid="cm-scan-note">{scanNote}</p>{/if}
          {#each plan.inputs as i, k (i.key)}
            {@const serial = plan.picks[k]?.tracking === 'serial'}
            {@const total = sum(inputs[k] ?? [])}
            <fieldset class="card stack-tight">
              <legend>
                {i.mode === 'install' ? 'Installs' : i.mode === 'uninstall' ? 'Removes' : ''}
                {i.name} <span class="small muted">{i.qty} {i.blank ? blanks(i.qty) : (i.unit ?? '')} planned{i.via_mix ? ` · in ${i.via_mix}` : ''}{plan.picks[k]?.source === 'check' ? ' · from the part check' : plan.picks[k]?.source === 'number' ? ' · from the measured amount' : ''}</span>
              </legend>
              {#if i.blank}
                <p class="small" data-testid="cm-blank">
                  Blank {blankText(i.blank)}{Number(i.have_preferred) > 0 ? ` · ${i.have_preferred} of ${i.have} from pieces already this size` : ''}. Pieces already this size come first, then those needing the fewest cuts (per blank); offcuts get their own number.
                </p>
              {/if}
              {#each inputs[k] ?? [] as r, j (j)}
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
                  <button type="button" class="button icon" aria-label={`Remove this ${i.name} line`} onclick={() => (inputs[k] = inputs[k]!.filter((_, x) => x !== j))}>✕</button>
                </div>
                {@const piece = i.blank ? plan.picks[k]?.candidates.find((c) => c.item_id === r.item_id) : undefined}
                {@const cut = drawings[`${k}:${r.item_id}`]}
                {#if piece?.size && cut}<CutDrawing piece={piece.size} {cut} kerf={plan.picks[k]?.kerf ?? '3.175'} />{/if}
              {/each}
              <div class="row wrap small">
                {#if (plan.picks[k]?.candidates.length ?? 0) > (inputs[k]?.length ?? 0)}<button type="button" class="button small" onclick={() => addRow(k)}>+ Another</button>{/if}
                {#if !serial}<span class="muted">Picked {total} of {i.qty} {i.blank ? blanks(i.qty) : (i.unit ?? '')}</span>{/if}
                {#if i.short !== '0'}<span class="range-out">Only {i.have} {i.blank ? `${blanks(i.have)} in the pieces that fit` : `${i.unit ?? ''} in stock`}</span>{/if}
                {#if i.mode === 'uninstall'}<span class="muted">Goes back to {locName(inputs[k]?.[0]?.to ?? 'root')}</span>{/if}
              </div>
            </fieldset>
          {/each}
        </section>
      {/if}

      {#if plan.install_targets.length}
        <label>
          Install into
          <select bind:value={installInto} required>
            <option value="">Choose the item it goes into…</option>
            {#each plan.install_targets as t (t.item_id)}<option value={t.item_id}>{t.label}</option>{/each}
          </select>
        </label>
      {/if}

      {#if plan.mixes.length}
        <section class="stack-tight" aria-labelledby="cm-mix">
          <h3 id="cm-mix">Recipes made</h3>
          {#each plan.mixes as m, k (m.part_id)}
            <label class="row wrap">
              <span class="grow">{m.name}: {m.mixed} {m.unit ?? ''} made. Left over or wasted:</span>
              <input class="short" inputmode="decimal" bind:value={waste[k]} />
              <span class="small muted">{m.unit ?? ''}</span>
            </label>
          {/each}
        </section>
      {/if}

      {#if error}<p class="field-error" role="alert">{error}</p>{/if}
      <div class="row">
        <span class="grow"></span>
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button danger-solid" disabled={busy || !navigator.onLine}>{busy ? 'Completing…' : 'Complete run'}</button>
      </div>
      {#if !navigator.onLine}<p class="small muted">You’re offline. This run updates stock, so it can only be completed online.</p>{/if}
    </form>
  {:else}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</Dialog>
