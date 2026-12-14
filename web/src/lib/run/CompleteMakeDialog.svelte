<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import { runsApi, type MakeCompletion, type MakePlan } from './api';
  import type { RunConnection } from './connection.svelte';
  import { events as device } from './device';
  import { recentLocations, useLocation } from '../inventory/remember';
  import StockPicks, { type Row } from './StockPicks.svelte';

  // MAKE-07: the completion screen for a run that makes or uses parts. What was taken at the start
  // (MAKE-12) is listed; the rest is pre-filled (part checks, linked numbers, then
  // earliest-expiry-first) for what was really made, good and scrapped. The server checks it all
  // again and posts the stock and completes the run together, or does neither (MAKE-08, INV-02).
  let {
    open = $bindable(false),
    conn,
    issues,
    workspaceId = null,
  }: { open: boolean; conn: RunConnection; issues: number; workspaceId?: string | null } = $props();

  let plan = $state<MakePlan | null>(null);
  let error = $state('');
  let busy = $state(false);
  let inputs = $state<Row[][]>([]);
  let outputs = $state<{ good: string; scrapped: string; reason: string; location: string }[]>([]);
  let waste = $state<string[]>([]);
  let installInto = $state('');
  let confirmed = $state(false);
  // What the plan was made for (good + scrapped of each output), so a change re-plans the inputs.
  let plannedFor = $state('');
  // The completion event is made once per opening, so a retry after a lost reply is the same event.
  let event = $state<ReturnType<typeof device.make> | null>(null);

  const fill = (p: MakePlan) => (inputs = p.inputs.map((_, k) => (p.picks[k]?.picks ?? []).map((x) => ({ item_id: x.item_id, qty: x.qty, to: 'root' }))));

  $effect(() => {
    if (!open) return;
    untrack(async () => {
      plan = null;
      error = '';
      confirmed = false;
      event = device.make(conn.runId, { type: 'run.completed', payload: {} });
      try {
        const p = await runsApi.make(conn.runId);
        plan = p;
        fill(p);
        // What's made goes where stock last went on this device (remembered defaults).
        const last = workspaceId ? recentLocations(workspaceId).find((id) => p.locations.some((l) => l.id === id)) : undefined;
        outputs = p.outputs.map((o) => ({ good: o.qty, scrapped: '', reason: '', location: last ?? 'root' }));
        plannedFor = p.outputs.map((o) => Number(o.qty)).join(',');
        waste = p.mixes.map(() => '0');
        installInto = '';
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    });
  });

  // MAKE-07: 2 good and 1 scrapped used 3 runs' worth: what was used is planned again for that.
  const made = $derived(outputs.map((o) => (Number(o.good) || 0) + (Number(o.scrapped) || 0)));
  $effect(() => {
    const key = made.join(',');
    if (!plan || !open || key === untrack(() => plannedFor) || made.some((n) => !Number.isFinite(n) || n < 0)) return;
    const t = setTimeout(async () => {
      try {
        const p = await runsApi.make(conn.runId, made.map(String));
        if (made.join(',') !== key) return;
        plan = p;
        plannedFor = key;
        fill(p);
      } catch {
        // Keep the last plan; the server checks again on completing.
      }
    }, 350);
    return () => clearTimeout(t);
  });

  // Told before completing (and confirmed): more made than planned, or picks that don't add up.
  const warnings = $derived.by((): string[] => {
    if (!plan) return [];
    const out: string[] = [];
    plan.outputs.forEach((o, k) => {
      if ((made[k] ?? 0) > Number(o.qty)) out.push(`${o.name}: ${made[k]} made (good and scrapped), but the run planned ${o.qty}.`);
    });
    plan.inputs.forEach((i, k) => {
      if (plan!.picks[k]?.tracking === 'serial' || i.mode !== 'consume') return;
      const picked = (inputs[k] ?? []).filter((r) => r.item_id).reduce((t, r) => t + (Number(r.qty) || 0), 0);
      const want = Number(i.remaining);
      const u = i.blank ? (want === 1 ? 'blank' : 'blanks') : (i.unit ?? '');
      if (picked !== want) out.push(`${i.name}: ${picked} picked, but ${want} ${u} ${Number(i.taken_qty) > 0 ? 'more are' : 'are'} needed for what was made.`);
    });
    return out;
  });
  const overPlan = $derived(!!plan && plan.outputs.some((o, k) => (made[k] ?? 0) > Number(o.qty)));
  const replanning = $derived(!!plan && made.join(',') !== plannedFor);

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
      ...(overPlan && confirmed ? { over_plan: true } : {}),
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
        <StockPicks
          {plan}
          bind:rows={inputs}
          shown={() => true}
          heading="Used"
          headingId="cm-used"
          note={replanning ? 'Planning what was used for what was made…' : made.some((n, k) => n !== Number(plan!.outputs[k]?.qty)) ? `What was used is planned for ${made.join(' + ')} made (good and scrapped).` : ''}
        />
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

      {#if warnings.length}
        <div class="banner banner-warn small stack-tight" role="alert" data-testid="cm-warnings">
          <strong>Check before completing:</strong>
          <ul class="stack-tight">{#each warnings as w (w)}<li>{w}</li>{/each}</ul>
          <label class="row"><input type="checkbox" bind:checked={confirmed} /> I’ve checked it: complete anyway</label>
        </div>
      {/if}
      {#if error}<p class="field-error" role="alert">{error}</p>{/if}
      <div class="row">
        <span class="grow"></span>
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button danger-solid" disabled={busy || !navigator.onLine || replanning || (warnings.length > 0 && !confirmed)}>{busy ? 'Completing…' : 'Complete run'}</button>
      </div>
      {#if !navigator.onLine}<p class="small muted">You’re offline. This run updates stock, so it can only be completed online.</p>{/if}
    </form>
  {:else}
    <p class="field-error" role="alert">{error}</p>
  {/if}
</Dialog>
