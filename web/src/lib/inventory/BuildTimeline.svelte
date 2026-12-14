<script lang="ts">
  import { onDestroy } from 'svelte';
  import { navigate } from '../router.svelte';
  import { procedureNumber } from '../numbers';
  import { inventory, type BuildPlan, type BuildRow } from './api';
  import type { InventoryLive } from './live.svelte';
  import { addDays, dayText, daysBetween, localToday, shortDate, ticks } from './timeline';

  // BOM-09: how long this part would take to build if we started today. Its BOM, expanded: each
  // part a procedure makes (runs × its build time, or the part's lead time, whichever is longer),
  // each part bought (its lead time, ordered today) and what stock on hand already covers. Bars
  // run forward from today; the longest chain, which sets the date, is highlighted. A Gantt chart
  // on a computer; on a phone each row's bar sits under its name. It sits under "Can we build
  // it?" (BuildCheck.svelte), for the quantity asked there.
  let { live, workspaceId, partId, revId, qty }: { live: InventoryLive; workspaceId: string; partId: string; revId: string; qty: string } = $props();

  let useStock = $state(true);
  let plan = $state<BuildPlan | null>(null);
  let error = $state('');
  const year = new Date().getFullYear();

  let seq = 0;
  async function load() {
    const mine = ++seq;
    try {
      const p = await inventory(workspaceId).buildPlan(partId, revId, qty, useStock, localToday());
      if (mine !== seq) return;
      plan = p;
      error = '';
    } catch (e) {
      if (mine === seq) error = e instanceof Error ? e.message : String(e);
    }
  }
  // Reloads when what's asked changes: the first load at once, typing after a pause. (It reads
  // only the inputs, so its own result doesn't set it off again.)
  let loadedOnce = false;
  $effect(() => {
    void [qty, useStock, revId, partId];
    const t = setTimeout(load, loadedOnce ? 250 : 0);
    loadedOnce = true;
    return () => clearTimeout(t);
  });
  // Stock and parts change under it (STK-07): keep it current.
  // svelte-ignore state_referenced_locally
  const off = live.on({ stock: () => load(), parts: () => load() });
  onDestroy(off);

  // The chart's span: today to done, at least a day so a same-day build still draws.
  const span = $derived(Math.max(1, plan?.days ?? 1));
  const pct = (d: string) => (plan ? (daysBetween(plan.today, d) / span) * 100 : 0);
  const marks = $derived(plan ? ticks(span) : []);

  function detail(r: BuildRow): string {
    if (r.kind === 'stock') return `${r.need} in stock`;
    if (r.kind === 'buy') {
      const lead = r.flags.includes('no_lead_time') ? 'no lead time' : `${dayText(r.days)} lead time`;
      return `Buy ${r.qty}${Number(r.in_stock) > 0 ? ` (${r.in_stock} in stock)` : ''} · ${lead}`;
    }
    const parts: string[] = [];
    if (r.maker) {
      const num = procedureNumber(r.maker.code, r.maker.letter);
      parts.push(`${num ?? r.maker.title} × ${r.runs} ${r.runs === 1 ? 'run' : 'runs'}`);
    } else parts.push(`Make ${r.qty}`);
    if (Number(r.in_stock) > 0) parts.push(`${r.in_stock} in stock`);
    if (r.hours) parts.push(`${Number(r.hours)} h hands-on`);
    parts.push(dayText(r.days));
    return parts.join(' · ');
  }

  // What the chart had to guess, said once each below it.
  const notes = $derived.by(() => {
    const out: string[] = [];
    const named = (f: BuildRow['flags'][number]) => [...new Set(plan?.rows.filter((r) => r.flags.includes(f)).map((r) => r.name) ?? [])];
    const list = (n: string[]) => (n.length > 3 ? `${n.slice(0, 3).join(', ')} and ${n.length - 3} more` : n.join(', '));
    // MAKE-01: a procedure that makes an earlier revision isn't "no procedure": say which, and
    // that it needs revising to make this one.
    for (const r of plan?.rows ?? []) {
      for (const m of r.other_makers ?? []) {
        const num = procedureNumber(m.code, m.letter);
        const makes = m.makes_letter ? `Rev ${m.makes_letter}` : 'another revision';
        const wanted = m.wanted_letter ? `Rev ${m.wanted_letter}` : 'this revision';
        out.push(`${m.title}${num ? ` (${num})` : ''} makes ${makes} of ${r.name}, not ${wanted}. Until a revision of it makes ${wanted}, the timeline uses the part’s own lead and build times.`);
      }
    }
    const noProc = [...new Set(plan?.rows.filter((r) => r.flags.includes('no_procedure') && !r.other_makers?.length).map((r) => r.name) ?? [])];
    if (noProc.length) out.push(`No locked procedure makes ${list(noProc)}, so ${noProc.length === 1 ? 'its' : 'their'} build time comes from the part.`);
    const noTime = named('no_time');
    if (noTime.length) out.push(`${list(noTime)} ${noTime.length === 1 ? 'has' : 'have'} no lead time or build time: counted as 1 day.`);
    const noLead = named('no_lead_time');
    if (noLead.length) out.push(`${list(noLead)} ${noLead.length === 1 ? 'has' : 'have'} no lead time: counted as ready today.`);
    if (named('truncated').length) out.push('This BOM is very large; only the first rows are shown.');
    return out;
  });
</script>

<section class="build-timeline stack-tight" aria-labelledby="sec-timeline">
  <div class="row wrap timeline-controls">
    <h3 id="sec-timeline" class="grow">Build timeline</h3>
    <label class="check-inline"><input type="checkbox" bind:checked={useStock} /> Use stock on hand</label>
  </div>
  <div class="stack-tight">
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if plan}
      <p class="timeline-summary" data-testid="timeline-summary">
        If started today, ready <strong>{shortDate(plan.done, year)}</strong>
        <span class="muted">· {plan.days === 0 ? 'today' : `${plan.days} ${plan.days === 1 ? 'day' : 'days'}`}{Number(plan.hours) > 0 ? ` · ${Number(plan.hours)} h hands-on` : ''}</span>
      </p>

      <div class="timeline" role="table" aria-label="Build timeline">
        <div class="tl-row tl-axis" role="row" aria-hidden="true">
          <div class="tl-label"></div>
          <div class="tl-track">
            {#each marks as m (m)}
              <span class="tl-tick" class:tl-tick-end={m === span && m > 0} style={`left:${(m / span) * 100}%`}>{m === 0 ? 'Today' : shortDate(addDays(plan.today, m), year)}</span>
            {/each}
          </div>
        </div>
        {#each plan.rows as r (r.key)}
          <div class="tl-row" class:tl-critical={r.critical} role="row" data-kind={r.kind} data-testid="timeline-row">
            <div class="tl-label" role="cell" style={`--depth:${r.depth}`}>
              <a class="tl-name" href={`/w/${workspaceId}/parts/${r.part_id}`} onclick={navigate}><span class="mono small">{r.ipn}</span> {r.name}</a>
              <span class="tl-detail small muted">
                {#if r.kind === 'make' && r.maker}<a href={`/p/${r.maker.procedure_id}/rev/${r.maker.letter}`} onclick={navigate}>{detail(r)}</a>{:else}{detail(r)}{/if}
              </span>
            </div>
            <div class="tl-track" role="cell">
              <span class="sr-only">{r.kind === 'stock' ? 'Ready today' : `${shortDate(r.start, year)} to ${shortDate(r.end, year)}`}{r.critical ? ', on the longest chain' : ''}</span>
              {#each marks as m (m)}<span class="tl-grid" style={`left:${(m / span) * 100}%`} aria-hidden="true"></span>{/each}
              {#if r.kind === 'stock' || r.days === 0}
                <span class="tl-point" class:tl-point-stock={r.kind === 'stock'} style={`left:${pct(r.start)}%`} aria-hidden="true" title={r.kind === 'stock' ? 'In stock' : 'Ready'}>{r.kind === 'stock' ? '✓' : ''}</span>
              {:else}
                <span
                  class="tl-bar tl-{r.kind}"
                  style={`left:${pct(r.start)}%;width:${Math.max(0.6, pct(r.end) - pct(r.start))}%`}
                  title={`${shortDate(r.start, year)} → ${shortDate(r.end, year)}`}
                  aria-hidden="true"><span class="tl-bar-text">{dayText(r.days)}</span></span
                >
              {/if}
            </div>
          </div>
        {/each}
      </div>
      <p class="small muted timeline-legend">
        <span class="tl-key tl-key-make" aria-hidden="true"></span> Made by a run
        <span class="tl-key tl-key-buy" aria-hidden="true"></span> Bought (lead time)
        <span class="tl-key tl-key-critical" aria-hidden="true"></span> Longest chain: sets the date
      </p>
      {#each notes as n (n)}<p class="small warn-text">{n}</p>{/each}
    {:else if !error}
      <p class="muted small">Working it out…</p>
    {/if}
  </div>
</section>
