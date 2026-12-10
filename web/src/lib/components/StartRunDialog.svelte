<script lang="ts">
  import type { ProcedureDetail } from '../api';
  import { deviceTimezone, uuidv7 } from '../ids';
  import { revisionApi } from '../editor/revisions';
  import { isNetworkError } from '../offline/cache';
  import { runsApi } from '../run/api';
  import type { Person } from '../api';
  import { startRunOffline } from '../run/connection.svelte';
  import { events } from '../run/device';
  import { router } from '../router.svelte';
  import { session } from '../session.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import Dialog from './Dialog.svelte';
  import PeoplePicker from './PeoplePicker.svelte';

  // RUN-01..04: start a run of an active locked revision, optionally with a deadline and assignees.
  let {
    open = $bindable(false),
    procedure,
    revision = null,
  }: { open: boolean; procedure: ProcedureDetail; revision?: { id: string; letter: string; content_hash: string | null } | null } = $props();

  const runnable = $derived(procedure.revisions.filter((r) => r.state === 'locked' && !r.inactive));
  let revisionId = $state('');
  let name = $state('');
  let deadline = $state('');
  let assignees = $state<Person[]>([]);
  let busy = $state(false);
  const tz = deviceTimezone();

  const chosen = $derived(runnable.find((r) => r.id === revisionId));
  // Every revision is listed, so it's clear why a draft can't be picked.
  const why = (r: ProcedureDetail['revisions'][number]) => (r.inactive ? 'inactive' : r.state === 'draft' ? 'draft — lock it to start a run' : '');
  // RUN-03a: a preview of the number the server will give it (best effort; it decides).
  let nextNumber = $state<number | null>(null);

  $effect(() => {
    if (!open) return;
    revisionId = revision && runnable.some((r) => r.id === revision.id) ? revision.id : (runnable.at(-1)?.id ?? '');
    name = '';
    deadline = '';
    assignees = [];
    nextNumber = null;
    runsApi
      .list(procedure.id, { showInactive: true })
      .then((runs) => (nextNumber = Math.max(0, ...runs.map((r) => r.number ?? 0)) + 1))
      .catch(() => {});
  });

  async function start(e: SubmitEvent) {
    e.preventDefault();
    if (!chosen?.content_hash) return;
    busy = true;
    const runId = uuidv7();
    const created = events.make(runId, {
      type: 'run.created',
      payload: {
        revision_id: chosen.id,
        content_hash: chosen.content_hash,
        name: name.trim(),
        deadline: deadline ? { utc_ms: new Date(deadline).getTime(), tz } : null,
        assignees: assignees.map((a) => a.id),
      },
    });
    try {
      if (!navigator.onLine) throw new TypeError('offline');
      const res = await runsApi.create(created);
      open = false;
      router.go(`/r/${res.id}`);
    } catch (e) {
      if (!isNetworkError(e)) {
        feedback.toast(e instanceof Error ? e.message : String(e), 'error');
      } else {
        // OFF-03: no connection — start it on this device; it syncs when you're back online.
        const ok = await feedback.attempt(async () => {
          const rev = await revisionApi.get(chosen.id);
          await startRunOffline(created as Parameters<typeof startRunOffline>[0], { procedure_id: procedure.id, procedure_title: procedure.title, letter: chosen.letter }, rev.content);
        });
        if (ok !== undefined) {
          feedback.toast('Run started on this device. It will sync when you’re back online.');
          open = false;
          router.go(`/r/${runId}`);
        }
      }
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Start a run">
  <form class="stack" onsubmit={start}>
    <label>
      Revision
      <select bind:value={revisionId}>
        {#if runnable.length === 0}<option value="" disabled>No locked revision yet</option>{/if}
        {#each [...procedure.revisions].reverse() as r (r.id)}
          <option value={r.id} disabled={!!why(r)}>Rev {r.letter}{why(r) ? ` — ${why(r)}` : ''}</option>
        {/each}
      </select>
    </label>
    {#if runnable.length === 0}
      <p class="banner small">Runs start from a locked revision. Open the draft and lock it when it’s ready.</p>
    {:else}
      {#if chosen}
        <p class="muted small">
          This will be <strong>{procedure.title} Rev {chosen.letter} Run {nextNumber ?? 'N'}</strong>. Runs are numbered automatically.
        </p>
      {/if}
      <label>
        Name (optional)
        <input bind:value={name} maxlength="200" placeholder="e.g. Night test, Unit 4" />
      </label>
      <label>
        Deadline (optional)
        <input type="datetime-local" bind:value={deadline} />
        <span class="muted small">In your timezone, {tz}. Shown to others in theirs. No reminders are sent.</span>
      </label>

      <fieldset class="stack-tight">
        <legend>Assign to (optional)</legend>
        {#if !procedure.workspace?.role}
          <p class="muted small">Runs can be assigned to members of this procedure's workspace, and you're not one of them.</p>
        {:else}
          <PeoplePicker
            workspaceId={procedure.workspace.id}
            chosen={assignees}
            onadd={(u) => (assignees = [...assignees, u])}
            onremove={(id) => (assignees = assignees.filter((x) => x.id !== id))}
          />
        {/if}
      </fieldset>

    {/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy || !chosen}>Start run</button>
    </div>
  </form>
</Dialog>
