<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import { navigate } from '../router.svelte';
  import { procedureNumber } from '../numbers';
  import { inventory, type BuildPlan, type BuildRow } from './api';
  import type { InventoryLive } from './live.svelte';
  import { calendarDays, dayText, daysBetween, localToday, longDate, monthSpans, numbered, shortDate } from './timeline';

  // BOM-09: how long this part would take to build if we started today. Its BOM, expanded: each
  // part a procedure makes (runs × its build time, or the part's lead time, whichever is longer),
  // each part bought (its lead time, ordered today; two weeks when none is known) and what stock
  // on hand already covers. Drawn as a calendar: a column a day from today to the day it's ready,
  // weekends shaded, bars over the days each task takes; the longest chain, which sets the date,
  // is highlighted. Names stay put while the days scroll sideways when there are too many to fit.
  // It sits under "Can we build it?" (BuildCheck.svelte), for the quantity asked there.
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

  // The calendar: a column a day, today to the day it's ready.
  let width = $state(0);
  const phone = $derived(width > 0 && width < 560);
  // On a phone each name sits on a line of its own above its bar, so the days get the whole width.
  const labelW = $derived(phone ? 0 : Math.round(Math.min(300, Math.max(200, width * 0.3))));
  // At least a week, so a quick build still reads as a calendar; the days after it's ready are dimmed.
  const days = $derived(plan ? calendarDays(plan.today, Math.max(plan.days + 1, 7)) : []);
  const last = $derived(plan?.days ?? 0);
  // Room after the last day for a short bar's day count.
  const tail = 30;
  // Days shrink to fit the whole plan (the answer is at its end); only past ~4 px a day does it
  // scroll, with a fade at the edge to say so, starting at the end, where the ready day is.
  const dayW = $derived(Math.max(4, Math.min(48, Math.floor((width - labelW - tail - 2) / Math.max(1, days.length)))));
  const dense = $derived(dayW < 10);
  const tight = $derived(dayW < 14);
  let scroller = $state<HTMLElement | null>(null);
  let scrollable = $state(false);
  let atStart = $state(true);
  let atEnd = $state(false);
  function edges() {
    if (!scroller) return;
    scrollable = scroller.scrollWidth > scroller.clientWidth + 1;
    atStart = scroller.scrollLeft <= 2;
    atEnd = scroller.scrollLeft + scroller.clientWidth >= scroller.scrollWidth - 2;
  }
  let shownFor = '';
  $effect(() => {
    void [dayW, days.length, width];
    const key = plan ? `${plan.today}/${plan.days}` : '';
    tick().then(() => {
      if (scroller && key && key !== shownFor && scroller.scrollWidth > scroller.clientWidth + 1) {
        shownFor = key;
        scroller.scrollLeft = scroller.scrollWidth;
      }
      edges();
    });
  });
  // A date resting on a guess (a lead or build time nobody gave) says so.
  const estimate = $derived(!!plan?.rows.some((r) => r.critical && (r.flags.includes('no_lead_time') || r.flags.includes('no_time'))));
  const assumed = (r: BuildRow) => r.flags.includes('no_lead_time') || r.flags.includes('no_time');
  const months = $derived(monthSpans(days, year, dayW * 10 > 90));
  const monthLabel = (m: { n: number; name: string; short: string }) => (m.n * dayW >= m.name.length * 8 + 6 ? m.name : m.n * dayW >= 28 ? m.short : '');
  // The ready day's number names its month when the month's own label had no room.
  const doneMonth = $derived.by(() => {
    const m = [...months].reverse().find((x) => x.from <= last);
    return m && !monthLabel(m) ? `${m.short} ` : '';
  });
  const weekdays = $derived(dayW >= 18);
  const HEAD_ROWS = $derived(weekdays ? 3 : 2);
  const col = (i: number) => i + 2;
  const at = (d: string) => (plan ? daysBetween(plan.today, d) : 0);
  const WEEKDAY = ['S', 'M', 'T', 'W', 'T', 'F', 'S'];

  function detail(r: BuildRow): string {
    if (r.kind === 'stock') return `✓ ${r.need} in stock`;
    if (r.kind === 'buy') {
      const lead = r.flags.includes('no_lead_time') ? `${dayText(r.days)} lead time (assumed)` : `${dayText(r.days)} lead time`;
      return `Buy ${r.qty}${Number(r.in_stock) > 0 ? ` (${r.in_stock} in stock)` : ''} · ${lead}`;
    }
    const parts: string[] = [];
    if (r.maker) {
      const num = procedureNumber(r.maker.code, r.maker.letter);
      parts.push(`${num ?? r.maker.title} × ${r.runs} ${r.runs === 1 ? 'run' : 'runs'}`);
    } else parts.push(`Make ${r.qty}`);
    if (Number(r.in_stock) > 0) parts.push(`${r.in_stock} in stock`);
    if (r.hours) parts.push(`${Number(r.hours)} h hands-on`);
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
    if (noLead.length) out.push(`${list(noLead)} ${noLead.length === 1 ? 'has' : 'have'} no lead time: assumed 2 weeks.`);
    if (named('truncated').length) out.push('This BOM is very large; only the first rows are shown.');
    return out;
  });
</script>

<section class="build-timeline" aria-labelledby="sec-timeline">
  <div class="bt-head">
    <svg class="bt-icon" viewBox="0 0 24 24" aria-hidden="true"><rect x="3.5" y="5" width="17" height="15" rx="2.5" /><path d="M3.5 10h17M8 3v4M16 3v4" /></svg>
    <div class="bt-title">
      <h3 id="sec-timeline">Build timeline</h3>
      <p class="bt-sub">If {qty} {Number(qty) === 1 ? 'is' : 'are'} started today</p>
    </div>
    {#if plan}
      <dl class="bt-ready">
        <dt>Ready</dt>
        <dd>{longDate(plan.done, year)}</dd>
        {#if estimate}<dd class="bt-estimate">Estimate: uses an assumed lead time</dd>{/if}
      </dl>
    {/if}
  </div>
  <div class="bt-facts" data-testid="timeline-summary">
    {#if plan}
      <dl class="bt-summary">
        <div class="bt-stat"><dt>Takes</dt><dd>{plan.days === 0 ? 'Today' : `${plan.days} ${plan.days === 1 ? 'day' : 'days'}`}</dd></div>
        {#if Number(plan.hours) > 0}<div class="bt-stat"><dt>Hands-on</dt><dd>{Number(plan.hours)} h</dd></div>{/if}
      </dl>
    {/if}
    <label class="check-inline"><input type="checkbox" bind:checked={useStock} /> Use stock on hand</label>
  </div>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if plan}
    <div class="bt-frame" class:bt-fade={scrollable && !atEnd} class:bt-fade-start={scrollable && !atStart} style={`--label-w:${labelW}px`} bind:clientWidth={width}>
      <div class="bt-scroll" bind:this={scroller} onscroll={edges}>
        <div
          class="bt-chart"
          class:bt-stacked={phone}
          class:bt-dense={dense}
          class:bt-tight={tight}
          role="table"
          aria-label="Build timeline"
          style={`grid-template-columns:${labelW}px repeat(${days.length}, ${dayW}px) minmax(${tail}px, 1fr);grid-template-rows:repeat(${HEAD_ROWS + plan.rows.length}, auto);--day-w:${dayW}px`}
        >
          <!-- A column a day behind everything: weekends shaded, weeks and months ruled. -->
          {#each days as d (d.i)}
            <span
              class="bt-col"
              class:bt-weekend={d.dow === 0 || d.dow === 6}
              class:bt-monday={d.dow === 1}
              class:bt-month={d.dom === 1}
              class:bt-today={d.i === 0}
              class:bt-done={d.i === last}
              class:bt-after={d.i > last}
              style={`grid-column:${col(d.i)}`}
              aria-hidden="true"
            ></span>
          {/each}

          <div class="bt-row bt-axis bt-months" style="grid-row:1" aria-hidden="true">
            <span class="bt-label bt-corner"></span>
            {#each months as m (m.from)}<span class="bt-monthname" style={`grid-column:${col(m.from)} / span ${m.n}`}>{monthLabel(m)}</span>{/each}
          </div>
          {#if weekdays}
            <div class="bt-row bt-axis" style="grid-row:2" aria-hidden="true">
              <span class="bt-label bt-corner"></span>
              {#each days as d (d.i)}<span class="bt-dow" class:bt-weekend-text={d.dow === 0 || d.dow === 6} style={`grid-column:${col(d.i)}`}>{WEEKDAY[d.dow]}</span>{/each}
            </div>
          {/if}
          <div class="bt-row bt-axis bt-daynums" style={`grid-row:${HEAD_ROWS}`} aria-hidden="true">
            <span class="bt-label bt-corner"></span>
            {#each days as d (d.i)}
              {#if numbered(d, dayW, last) || (d.i > last && d.i === days.length - 1 && dayW >= 18)}
                <span class="bt-num" class:bt-num-today={d.i === 0} class:bt-num-done={d.i === last && last > 0} class:bt-num-after={d.i > last} style={`grid-column:${col(d.i)}`}>{d.i === last && last > 0 ? doneMonth : ''}{d.dom}</span>
              {/if}
            {/each}
          </div>

          {#each plan.rows as r, k (r.key)}
            {@const s = at(r.start)}
            {@const e = at(r.end)}
            {@const wide = (e - s) * dayW >= 40}
            <div class="bt-row tl-row" class:tl-critical={r.critical} class:bt-row-stock={r.kind === 'stock'} role="row" data-kind={r.kind} data-testid="timeline-row" style={`grid-row:${HEAD_ROWS + 1 + k}`}>
              <div class="bt-label" role="cell" style={`--depth:${r.depth}`}>
                <span class="bt-label-in">
                  <a class="bt-name" href={`/w/${workspaceId}/parts/${r.part_id}`} onclick={navigate} title={`${r.ipn} ${r.name}`}><span class="mono">{r.ipn}</span> {r.name}</a>
                  <span class="bt-detail" class:bt-detail-stock={r.kind === 'stock'}>
                    {#if r.kind === 'make' && r.maker}<a href={`/p/${r.maker.procedure_id}/rev/${r.maker.letter}`} onclick={navigate}>{detail(r)}</a>{:else}{detail(r)}{/if}
                  </span>
                </span>
              </div>
              <div class="bt-track" role="cell" style={`grid-column:2 / -1`}>
                <span class="sr-only">{r.kind === 'stock' ? 'Ready today' : `${dayText(r.days)}${assumed(r) ? ' (assumed)' : ''}, ${shortDate(r.start, year)} to ${shortDate(r.end, year)}`}{r.critical ? ', on the longest chain' : ''}</span>
              </div>
              {#if r.kind === 'stock'}
                <span class="bt-stock" style={`grid-column:${col(s)}`} title="In stock" aria-hidden="true">✓</span>
              {:else if e === s}
                <span class="bt-point" style={`grid-column:${col(s)}`} title="Ready" aria-hidden="true"></span>
              {:else}
                <span
                  class="bt-bar bt-{r.kind}"
                  class:bt-bar-narrow={!wide}
                  class:bt-bar-end={!wide && e === last}
                  class:bt-assumed={assumed(r)}
                  style={`grid-column:${col(s)} / ${col(e)}`}
                  title={`${r.name}: ${shortDate(r.start, year)} → ${shortDate(r.end, year)} (${dayText(r.days)}${assumed(r) ? ', assumed' : ''})`}
                  aria-hidden="true"><span class="bt-bar-text">{dayText(r.days)}{assumed(r) ? '?' : ''}</span></span
                >
              {/if}
            </div>
          {/each}
        </div>
      </div>
    </div>
    <ul class="bt-legend small" aria-label="Key">
      <li><span class="bt-key bt-key-make" aria-hidden="true"></span> Made</li>
      <li><span class="bt-key bt-key-buy" aria-hidden="true"></span> Bought</li>
      <li><span class="bt-key bt-key-critical" aria-hidden="true"></span><span class="bt-key bt-key-critical-buy" aria-hidden="true"></span> Sets the ready date</li>
      <li><span class="bt-key bt-key-assumed" aria-hidden="true"></span> Assumed time</li>
    </ul>
    {#if notes.length}
      <ul class="bt-notes small">{#each notes as n (n)}<li>{n}</li>{/each}</ul>
    {/if}
  {:else if !error}
    <p class="muted small">Working it out…</p>
  {/if}
</section>
