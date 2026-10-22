<script lang="ts">
  import type { ProcedureDetail } from '../api';
  import { deviceTimezone, uuidv7 } from '../ids';
  import { revisionApi } from '../editor/revisions';
  import { isNetworkError } from '../offline/cache';
  import { runsApi, type OrgUser } from '../run/api';
  import { startRunOffline } from '../run/connection.svelte';
  import { events } from '../run/device';
  import { router } from '../router.svelte';
  import { session } from '../session.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import Dialog from './Dialog.svelte';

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
  let assignees = $state<OrgUser[]>([]);
  let query = $state('');
  let people = $state<OrgUser[]>([]);
  let busy = $state(false);
  const tz = deviceTimezone();

  const chosen = $derived(runnable.find((r) => r.id === revisionId));
  const today = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' }).format(new Date());

  $effect(() => {
    if (!open) return;
    revisionId = revision?.id ?? runnable.at(-1)?.id ?? '';
    deadline = '';
    assignees = [];
    query = '';
    people = [];
  });
  $effect(() => {
    // RUN-03 default name, kept in step with the chosen revision.
    if (open && chosen) name = `${procedure.title} Rev ${chosen.letter} — ${today}`;
  });

  async function search() {
    people = (await feedback.attempt(() => runsApi.orgUsers(query))) ?? [];
  }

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
  {#if runnable.length === 0}
    <p>Lock a revision first. Runs can only be started from a locked revision.</p>
  {:else}
    <form class="stack" onsubmit={start}>
      <label>
        Revision
        <select bind:value={revisionId}>
          {#each [...runnable].reverse() as r (r.id)}<option value={r.id}>Rev {r.letter}</option>{/each}
        </select>
      </label>
      <label>
        Run name
        <input bind:value={name} required maxlength="200" />
      </label>
      <label>
        Deadline (optional)
        <input type="datetime-local" bind:value={deadline} />
        <span class="muted small">In your timezone, {tz}. Shown to others in theirs. No reminders are sent.</span>
      </label>

      <fieldset class="stack-tight">
        <legend>Assign to (optional)</legend>
        {#if !session.me?.org_id}
          <p class="muted small">You're not in an organization, so runs can't be assigned.</p>
        {:else}
          {#if assignees.length}
            <ul class="chips">
              {#each assignees as a (a.id)}
                <li class="chip">
                  <span>{a.display_name}</span>
                  <button type="button" class="chip-remove" aria-label={`Unassign ${a.display_name}`} onclick={() => (assignees = assignees.filter((x) => x.id !== a.id))}>×</button>
                </li>
              {/each}
            </ul>
          {/if}
          <div class="row">
            <label class="grow"><span class="sr-only">Find people in your organization</span><input type="search" bind:value={query} placeholder="Name or email" onkeydown={(e) => e.key === 'Enter' && (e.preventDefault(), search())} /></label>
            <button type="button" class="button" onclick={search}>Find</button>
          </div>
          {#each people.filter((p) => !assignees.some((a) => a.id === p.id)) as p (p.id)}
            <button type="button" class="button wide" onclick={() => (assignees = [...assignees, p])}>+ {p.display_name} <span class="muted small">&nbsp;{p.email}</span></button>
          {/each}
        {/if}
      </fieldset>

      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button primary" disabled={busy || !chosen || !name.trim()}>Start run</button>
      </div>
    </form>
  {/if}
</Dialog>
