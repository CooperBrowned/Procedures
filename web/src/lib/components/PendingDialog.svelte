<script lang="ts">
  import { outbox } from '../offline/outbox.svelte';
  import type { EventDraft } from '../run/events';
  import { navigate } from '../router.svelte';
  import { formatTime } from '../time';
  import Dialog from './Dialog.svelte';

  // OFF-05: what's waiting on this device to reach the server.
  let { open = $bindable(false) }: { open: boolean } = $props();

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
  {#if outbox.status}<p class="banner" role="status">{outbox.status}</p>{/if}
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
      {#each outbox.items as i (i.id)}
        {@const d = i.draft as EventDraft}
        <li class="row wrap small">
          <a class="grow" href={`/r/${i.runId}`} onclick={(e) => ((open = false), navigate(e))}>{label[d.type] ?? d.type}</a>
          <span class="muted">{formatTime(i.createdAt)}</span>
          {#if i.error}<span class="field-error">{i.rejected ? 'Refused' : 'Failed'}: {i.error}</span>{/if}
        </li>
      {/each}
    </ul>
    <div class="row dialog-actions">
      <button class="button primary" disabled={outbox.syncing || !navigator.onLine} onclick={() => outbox.flush()}>{outbox.syncing ? 'Syncing…' : 'Sync now'}</button>
    </div>
  {/if}
</Dialog>
