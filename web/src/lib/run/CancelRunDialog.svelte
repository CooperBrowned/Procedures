<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import { runsApi, type MakePlan, type RunTaken } from './api';
  import { events as device } from './device';

  // MAKE-13: cancel a run. Stock taken for it goes back to stock by default; each line can be
  // marked scrapped instead (cut, damaged, contaminated). Un-cancelling it later needs the stock
  // taken again. Nothing is deleted: the run and its history stay, hidden from run lists.
  let {
    open = $bindable(false),
    runId,
    plan,
    ondone,
  }: { open: boolean; runId: string; plan: MakePlan | null; ondone: () => void } = $props();

  type Line = { t: RunTaken; name: string; amount: string; scrap: boolean };
  let lines = $state<Line[]>([]);
  let busy = $state(false);
  let error = $state('');
  // One event per opening, so a retry after a lost reply is the same cancel.
  let event = $state<ReturnType<typeof device.make> | null>(null);

  $effect(() => {
    if (!open) return;
    untrack(() => {
      error = '';
      event = device.make(runId, { type: 'run.inactive_set', payload: { inactive: true } });
      lines = (plan?.inputs ?? []).flatMap((i) =>
        i.taken.map((t) => ({
          t,
          name: i.name ?? i.ipn,
          amount: i.blank ? `1 blank${t.label ? ` (${t.label})` : ''}` : `${t.qty}${i.unit && i.unit !== 'ea' ? ` ${i.unit}` : ''}${t.label ? ` from ${t.label}` : ''}`,
          scrap: false,
        })),
      );
    });
  });

  async function cancel(e: SubmitEvent) {
    e.preventDefault();
    if (!event) return;
    busy = true;
    error = '';
    try {
      const r = await runsApi.cancel(
        runId,
        event,
        lines.map((l) => ({ id: l.t.id, as: l.scrap ? 'scrap' : 'good' })),
      );
      const status = r.results[0]?.status;
      if (status === 'accepted' || status === 'duplicate') {
        open = false;
        const back = lines.filter((l) => !l.scrap).length;
        feedback.toast(lines.length ? `Run cancelled. ${back} of ${lines.length} back in stock.` : 'Run cancelled.');
        ondone();
      } else error = r.results[0]?.reason ?? 'The run couldn’t be cancelled.';
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Cancel this run?">
  <form class="stack" onsubmit={cancel}>
    <p>It’s hidden from run lists and can’t be completed. Nothing is deleted; its history stays, and it can be un-cancelled.</p>
    {#if lines.length}
      <section class="stack-tight" aria-labelledby="cancel-stock">
        <h3 id="cancel-stock">Stock taken for it</h3>
        <p class="small muted">Back in stock unless you say it was scrapped.</p>
        <ul class="plain-list">
          {#each lines as l, k (l.t.id)}
            <li class="row wrap" data-testid="cancel-line">
              <span class="grow">{l.name} · {l.amount}</span>
              <div class="seg seg-small" role="group" aria-label={`${l.name} ${l.amount}`}>
                <button type="button" class="seg-btn" aria-pressed={!l.scrap} onclick={() => (lines[k]!.scrap = false)}>Back to stock</button>
                <button type="button" class="seg-btn" aria-pressed={l.scrap} onclick={() => (lines[k]!.scrap = true)}>Scrapped</button>
              </div>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Keep it</button>
      <button class="button danger-solid" disabled={busy || !navigator.onLine}>{busy ? 'Cancelling…' : 'Cancel run'}</button>
    </div>
    {#if !navigator.onLine}<p class="small muted">You’re offline. Its stock goes back as it’s cancelled, so this needs a connection.</p>{/if}
  </form>
</Dialog>
