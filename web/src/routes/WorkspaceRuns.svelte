<script lang="ts">
  import { isNoAccess } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import RunList from '../lib/components/RunList.svelte';
  import ProceduresSwitch from '../lib/nav/ProceduresSwitch.svelte';
  import { navigate } from '../lib/router.svelte';
  import { RUN_SORTS, runsApi, type RunSummary } from '../lib/run/api';

  // The Runs view (docs/ui-flows/runs/check-on-the-teams-runs.md): every run in the workspace,
  // in the order picked (UI-08; what I worked on last by default). Filters and the order are
  // remembered on this device.
  let { id }: { id: string } = $props();

  type Filters = { state: 'open' | 'completed'; assignee: '' | 'me' | 'none'; overdue: boolean; issues: boolean; sort: string | null };
  const KEY = 'procedures.runFilters';
  const saved = (() => {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Filters>;
    } catch {
      return {};
    }
  })();
  let f = $state<Filters>({ state: saved.state === 'completed' ? 'completed' : 'open', assignee: saved.assignee ?? '', overdue: !!saved.overdue, issues: !!saved.issues, sort: saved.sort ?? null });

  let runs = $state<RunSummary[] | null>(null);
  let assignees = $state<Record<string, string[]>>({});
  let error = $state('');
  let noAccess = $state(false);

  async function load() {
    try {
      const r = await runsApi.inWorkspace(id, { state: f.state, assignee: f.assignee || undefined, overdue: f.overdue, issues: f.issues, sort: f.sort ?? undefined });
      const by: Record<string, string[]> = {};
      for (const a of r.assignees) (by[a.run_id] ??= []).push(a.display_name);
      runs = r.runs;
      assignees = by;
      error = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    localStorage.setItem(KEY, JSON.stringify(f));
    void [f.state, f.assignee, f.overdue, f.issues, f.sort, id];
    load();
  });
  const filtered = $derived(f.assignee !== '' || f.overdue || f.issues);
</script>

{#if noAccess}
  <section class="stack"><PageHeader title="No access" /><p>You’re not a member of this workspace, or it doesn’t exist.</p></section>
{:else}
  <section class="stack">
    <PageHeader title="Runs" />
    <ProceduresSwitch workspaceId={id} current="runs" />

    <div class="row wrap">
      <div class="seg" role="group" aria-label="Open or completed">
        <button type="button" class="seg-btn" aria-pressed={f.state === 'open'} onclick={() => (f.state = 'open')}>Open</button>
        <button type="button" class="seg-btn" aria-pressed={f.state === 'completed'} onclick={() => (f.state = 'completed')}>Completed</button>
      </div>
      <label class="small">
        <span class="sr-only">Assigned to</span>
        <select bind:value={f.assignee} aria-label="Assigned to">
          <option value="">Assigned to anyone</option>
          <option value="me">Assigned to me</option>
          <option value="none">Assigned to nobody</option>
        </select>
      </label>
      {#if f.state === 'open'}<label class="chip-toggle"><input type="checkbox" bind:checked={f.overdue} /> Overdue</label>{/if}
      <label class="chip-toggle"><input type="checkbox" bind:checked={f.issues} /> With issues</label>
      <SortSelect options={RUN_SORTS} label="Sort runs" value={f.sort} onchange={(v) => (f.sort = v)} />
    </div>

    {#if runs}
      <RunList
        {runs}
        {assignees}
        showProcedure
        empty={filtered ? 'No runs match these filters.' : f.state === 'open' ? 'No open runs. Start one from a procedure.' : 'No completed runs yet.'}
      />
      {#if !runs.length && !filtered && f.state === 'open'}
        <p class="small"><a href={`/w/${id}/procedures`} onclick={navigate}>Go to procedures</a></p>
      {/if}
    {:else}
      <LoadState {error} onretry={load} />
    {/if}
  </section>
{/if}
