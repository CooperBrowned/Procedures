<script lang="ts" module>
  import type { Blank } from './raw';
  /** MAKE-12: the open run a use or cut from a stock item's page is for. */
  export type ForRun = { runId: string; title: string; key: string; remaining: string; blank: Blank | null; unit: string | null };
</script>

<script lang="ts">
  import { runsApi, type RunSummary } from '../run/api';

  // MAKE-12: using or cutting a piece from its own page can be for an open run that uses this
  // part: it's then taken for that run, as if from the run's Get stock, and needs no reason.
  // The runs are looked up once the dialog's "Use it in a run" is chosen (each open run's plan
  // says what it still needs); the run itself is picked here, none to start with.
  let { workspaceId, partId, value = $bindable(null) }: { workspaceId: string; partId: string; value?: ForRun | null } = $props();

  // The open runs looked at, newest first: enough for a shop's work in progress.
  const LOOK_AT = 25;
  let phase = $state<'loading' | 'ready'>('loading');
  let options = $state<ForRun[]>([]);
  let chosen = $state('');
  const title = (r: RunSummary) => `${r.procedure_title} Rev ${r.letter}${r.number ? ` Run ${r.number}` : ''}`;

  async function look() {
    phase = 'loading';
    try {
      const open = (await runsApi.inWorkspace(workspaceId, { state: 'open' })).runs.filter((r) => !r.inactive).slice(0, LOOK_AT);
      const plans = await Promise.all(open.map((r) => runsApi.make(r.id).catch(() => null)));
      options = open.flatMap((r, n) => {
        const ins = (plans[n]?.inputs ?? []).filter((i) => i.part_id === partId && i.takeable);
        const i = ins.find((x) => Number(x.remaining) > 0) ?? ins[0];
        return i ? [{ runId: r.id, title: title(r), key: i.key, remaining: i.remaining, blank: i.blank ?? null, unit: i.unit }] : [];
      });
    } catch {
      options = [];
    }
    phase = 'ready';
  }
  look();
  function pick(id: string) {
    chosen = id;
    value = options.find((o) => o.runId === id) ?? null;
  }
  const amount = (o: ForRun) => `${o.remaining} ${o.blank ? (o.remaining === '1' ? 'blank' : 'blanks') : (o.unit ?? '')}`.trim();
</script>

{#if phase === 'loading'}
  <p class="small muted" role="status">Looking for open runs that use this…</p>
{:else if options.length}
  <label>
    Which run
    <select value={chosen} onchange={(e) => pick((e.currentTarget as HTMLSelectElement).value)} data-testid="for-run" required>
      <option value="" disabled>Choose a run…</option>
      {#each options as o (o.runId)}<option value={o.runId}>{o.title}</option>{/each}
    </select>
  </label>
  {#if value}
    <p class="small muted">
      Taken for {value.title}{Number(value.remaining) > 0 ? `, which still needs ${amount(value)}` : ', which has all it needs already: this is extra'}. It counts when the run is completed.
    </p>
  {/if}
{:else}
  <p class="small muted" role="status">No open run uses this before it’s completed.</p>
{/if}
