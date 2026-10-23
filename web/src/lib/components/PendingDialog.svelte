<script lang="ts">
  import { signInUrl } from '../api';
  import { readCached } from '../offline/cache';
  import { outbox } from '../offline/outbox.svelte';
  import { runTitle, type Titled } from '../run/title';
  import type { EventDraft } from '../run/events';
  import { navigate, router } from '../router.svelte';
  import { formatTime } from '../time';
  import Dialog from './Dialog.svelte';

  // OFF-05: what's waiting on this device to reach the server.
  let { open = $bindable(false) }: { open: boolean } = $props();

  // One row per run, not per change: "Rev B — Tuesday check: 12 changes".
  let names = $state<Record<string, string>>({});
  const groups = $derived.by(() => {
    const by = new Map<string, typeof outbox.items>();
    for (const i of outbox.items) by.set(i.runId, [...(by.get(i.runId) ?? []), i]);
    return [...by.entries()].map(([runId, items]) => ({ runId, items, errors: items.filter((i) => i.error) }));
  });
  $effect(() => {
    if (!open) return;
    for (const g of groups) {
      if (names[g.runId]) continue;
      readCached<{ summary?: Titled & { name: string } }>(`/api/runs/${g.runId}`).then((d) => {
        if (d?.summary) names = { ...names, [g.runId]: runTitle(d.summary, d.summary.name) };
      });
    }
  });

  const label: Record<string, string> = {
    'run.created': 'Started a run',
    'run.renamed': 'Renamed a run',
    'run.deadline_set': 'Changed a deadline',
    'run.assigned': 'Assigned someone',
    'run.unassigned': 'Unassigned someone',
    'node.completed': 'Completed a step',
    'node.skipped': 'Skipped a step',
    'node.undone': 'Undid a step',
    'verify.checkbox_set': 'Changed a checkbox',
    'verify.number_set': 'Entered a number',
    'verify.text_committed': 'Entered text',
    'verify.image_added': 'Added a photo',
    'verify.image_removed': 'Removed a photo',
    'comment.added': 'Commented',
    'comment.edited': 'Edited a comment',
    'comment.hidden': 'Hid a comment',
    'run.completed': 'Completed a run',
    'run.inactive_set': 'Changed a run’s active state',
  };
</script>

<Dialog bind:open title="Waiting to sync">
  {#if outbox.status}
    <p class="banner" role="status">
      {outbox.status}
      {#if outbox.needsSignIn}<a href={signInUrl(router.path)}>Sign in</a>{/if}
    </p>
  {/if}
  {#if outbox.count === 0}
    <p class="muted">Everything on this device has reached the server.</p>
  {:else}
    <ul class="list">
      {#each outbox.blobs as b (b.sha)}
        <li class="row wrap small">
          <span class="grow">📷 Photo ({b.variant}) · {formatTime(b.createdAt)}</span>
          {#if b.error}<span class="field-error">{b.error}</span>{/if}
        </li>
      {/each}
      {#each groups as g (g.runId)}
        <li class="stack-tight">
          <div class="row wrap">
            <a class="grow" href={`/r/${g.runId}`} onclick={(e) => ((open = false), navigate(e))}>{names[g.runId] ?? 'Run'}</a>
            <span class="muted small">{g.items.length} change{g.items.length === 1 ? '' : 's'} · since {formatTime(g.items[0]!.createdAt)}</span>
          </div>
          {#if g.errors.length}
            <details class="small">
              <summary class="field-error">{g.errors.length} couldn’t be sent</summary>
              <ul class="list">
                {#each g.errors as i (i.id)}
                  {@const d = i.draft as EventDraft}
                  <li>{label[d.type] ?? d.type}: {i.rejected ? 'refused' : 'failed'}, {i.error}</li>
                {/each}
              </ul>
            </details>
          {/if}
        </li>
      {/each}
    </ul>
    <div class="row dialog-actions">
      <button class="button primary" disabled={outbox.syncing || !navigator.onLine} onclick={() => outbox.flush()}>{outbox.syncing ? 'Syncing…' : 'Sync now'}</button>
    </div>
  {/if}
</Dialog>
