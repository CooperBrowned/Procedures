<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import { flatNodes, runsApi, type History, type RunPayload } from './api';
  import type { Label, StoredEvent } from './events';

  // HIST-01..03: every event, with who, when (viewer's time, device timezone, UTC), labels and
  // the hash-chain check. Filter by step, person or kind.
  let { open = $bindable(false), runId, run, nodeFilter = $bindable('') }: { open: boolean; runId: string; run: RunPayload; nodeFilter?: string } = $props();

  let history = $state<(History & { people?: Record<string, string> }) | null>(null);
  let person = $state('');
  let kind = $state('');

  $effect(() => {
    if (open) {
      history = null;
      feedback.attempt(() => runsApi.history(runId)).then((h) => (history = h ?? null));
    }
  });

  const nodes = $derived(flatNodes(run.content));
  const numberOf = (id: string | undefined) => nodes.find((n) => n.node.id === id)?.number;
  const verificationLabel = (vid: string | undefined) => nodes.flatMap((n) => n.node.verifications).find((v) => v.id === vid)?.label;

  const describe: Record<string, (p: any) => string> = {
    'run.created': (p) => `started the run "${p.name}"`,
    'run.renamed': (p) => `renamed the run to "${p.name}"`,
    'run.deadline_set': (p) => (p.deadline ? `set the deadline to ${new Date(p.deadline.utc_ms).toLocaleString()}` : 'cleared the deadline'),
    'run.assigned': () => 'assigned someone',
    'run.unassigned': () => 'unassigned someone',
    'node.completed': () => 'completed',
    'node.skipped': (p) => `skipped: “${p.reason}”`,
    'node.undone': () => 'undid',
    'verify.checkbox_set': (p) => `${p.checked ? 'checked' : 'unchecked'} “${verificationLabel(p.verification_id) ?? ''}”`,
    'verify.number_set': (p) => `set “${verificationLabel(p.verification_id) ?? ''}” to ${p.value ?? '(empty)'}`,
    'verify.text_committed': (p) => `entered “${p.text}” for “${verificationLabel(p.verification_id) ?? ''}”`,
    'verify.image_added': (p) => `added a photo to “${verificationLabel(p.verification_id) ?? ''}”`,
    'verify.image_removed': (p) => `removed a photo from “${verificationLabel(p.verification_id) ?? ''}”`,
    'comment.added': (p) => `commented: “${p.text}”`,
    'comment.edited': (p) => `edited a comment: “${p.text}”`,
    'comment.hidden': () => 'hid a comment',
    'run.completed': () => 'completed the run',
    'run.inactive_set': (p) => (p.inactive ? 'cancelled the run, or marked it inactive' : 'un-cancelled the run, or reactivated it'),
  };

  const labelText: Record<Label | 'rejected', string> = {
    late_synced: 'Late-synced',
    post_completion: 'After completion (not applied)',
    clock_skew: 'Clock skew',
    superseded: 'Superseded',
    rejected: 'Rejected',
  };

  function labelsOf(e: StoredEvent): (Label | 'rejected')[] {
    const out: (Label | 'rejected')[] = [...(history?.labels[e.id] ?? [])];
    if (e.status.status === 'rejected') out.push('rejected');
    return out;
  }

  const fmt = (ms: number, tz?: string) => new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'medium', timeZone: tz }).format(new Date(ms));

  const shown = $derived(
    (history?.events ?? [])
      .filter((e) => !nodeFilter || ('node_id' in e.payload && (e.payload as { node_id?: string }).node_id === nodeFilter))
      .filter((e) => !person || e.actor_user_id === person)
      .filter((e) => !kind || e.type.startsWith(kind))
      .slice()
      .reverse(),
  );
  const people = $derived(Object.entries(history?.people ?? {}));
</script>

<Dialog bind:open title="Run history">
  {#if !history}
    <p class="muted">Loading…</p>
  {:else}
    <p class="chain small" class:chain-ok={history.chain.ok} class:chain-bad={!history.chain.ok}>
      {#if history.chain.ok}✓ History verified: every event is intact and in order.{:else}⚠ History check failed at event #{history.chain.broken_at}.{/if}
    </p>
    <div class="row wrap small">
      <label><span class="sr-only">Step</span>
        <select bind:value={nodeFilter}>
          <option value="">All steps</option>
          {#each nodes as n (n.node.id)}<option value={n.node.id}>{n.number} {n.node.title}</option>{/each}
        </select>
      </label>
      <label><span class="sr-only">Person</span>
        <select bind:value={person}>
          <option value="">Everyone</option>
          {#each people as [id, name] (id)}<option value={id}>{name}</option>{/each}
        </select>
      </label>
      <label><span class="sr-only">Kind</span>
        <select bind:value={kind}>
          <option value="">All changes</option>
          <option value="node.">Complete / skip / undo</option>
          <option value="verify.">Verifications</option>
          <option value="comment.">Comments</option>
          <option value="run.">Run</option>
        </select>
      </label>
    </div>
    <ol class="timeline">
      {#each shown as e (e.id)}
        {@const n = numberOf((e.payload as { node_id?: string }).node_id)}
        <li class="tl-item" class:tl-rejected={e.status.status === 'rejected'}>
          <div>
            <strong>{history.people?.[e.actor_user_id] ?? 'Someone'}</strong>
            {describe[e.type]?.(e.payload) ?? e.type}{#if n}&nbsp;<span class="muted">· step {n}</span>{/if}
          </div>
          <div class="muted small">
            <time title={`Device time ${fmt(e.wall_ms, e.tz)} (${e.tz}) · UTC ${new Date(e.wall_ms).toISOString()} · received ${new Date(e.received_ms).toISOString()}`}>{fmt(e.wall_ms)}</time>
          </div>
          {#if labelsOf(e).length}
            <div class="row wrap">{#each labelsOf(e) as l (l)}<span class="tag tag-warn">{labelText[l]}</span>{/each}</div>
          {/if}
          {#if e.status.status === 'rejected'}<p class="small field-error">Not applied: {e.status.reason}</p>{/if}
        </li>
      {:else}
        <li class="muted">Nothing matches these filters.</li>
      {/each}
    </ol>
  {/if}
</Dialog>
