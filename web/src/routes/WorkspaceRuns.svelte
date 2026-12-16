<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import { isNoAccess } from '../lib/api';
  import FiltersMenu from '../lib/components/FiltersMenu.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import RunList from '../lib/components/RunList.svelte';
  import { under, type TreeResponse } from '../lib/inventory/api';
  import { categoryChoices, categoryTree } from '../lib/inventory/categories';
  import { navigate, router } from '../lib/router.svelte';
  import { RUN_SORTS, runsApi, type RunSummary } from '../lib/run/api';
  import { setParam } from '../lib/urlstate';

  // The Runs view (docs/ui-flows/runs/check-on-the-teams-runs.md): every run in the workspace,
  // open or completed, searchable by serial or name (UI-07), filtered by who it's assigned to,
  // overdue, issues and category (RUN-24), in the order picked (UI-08; what I worked on last by
  // default). The filters and the order are remembered on this device; the search and category
  // are in the URL.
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
  const q = $derived(router.param('q') ?? '');
  const category = $derived(router.param('category') ?? '');

  let runs = $state<RunSummary[] | null>(null);
  let assignees = $state<Record<string, string[]>>({});
  let tree = $state<TreeResponse | null>(null);
  let error = $state('');
  let noAccess = $state(false);
  $effect(() => {
    categoryTree(id, true).then((t) => (tree = t));
  });

  let seq = 0;
  async function load() {
    const mine = ++seq;
    try {
      const cats = category === 'none' ? 'none' : category && tree ? under(tree.tree, category) : category ? [category] : undefined;
      const r = await runsApi.inWorkspace(id, { state: f.state, assignee: f.assignee || undefined, overdue: f.overdue, issues: f.issues, sort: f.sort ?? undefined, q, category: cats });
      if (mine !== seq) return;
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
    void [f.state, f.assignee, f.overdue, f.issues, f.sort, id, q, category, tree];
    const t = setTimeout(() => savedFirst(load), q ? 150 : 0);
    return () => clearTimeout(t);
  });
  const filterCount = $derived((f.assignee ? 1 : 0) + (f.overdue && f.state === 'open' ? 1 : 0) + (f.issues ? 1 : 0) + (category ? 1 : 0));
  const filtered = $derived(filterCount > 0 || !!q.trim());
  const choices = $derived(categoryChoices(tree));
</script>

{#if noAccess}
  <section class="stack"><PageHeader title="Runs" /><p>You’re not a member of this workspace, or it doesn’t exist.</p></section>
{:else}
  <section class="stack">
    <PageHeader title="Runs" />

    <nav class="inv-nav" aria-label="Open or completed">
      {#each [['open', 'Open'], ['completed', 'Completed']] as const as [key, label] (key)}
        <a href={`/w/${id}/runs`} aria-current={f.state === key ? 'page' : undefined} onclick={(e) => { e.preventDefault(); f.state = key; }}>{label}</a>
      {/each}
    </nav>

    <div class="row wrap toolbar">
      <input class="grow" type="search" aria-label="Search runs" placeholder="Procedure, run number, name…" value={q} oninput={(e) => setParam('q', (e.currentTarget as HTMLInputElement).value || null)} />
      <FiltersMenu count={filterCount}>
        <label>
          Assigned to
          <select bind:value={f.assignee}>
            <option value="">Anyone</option>
            <option value="me">Me</option>
            <option value="none">Nobody</option>
          </select>
        </label>
        {#if choices.length}
          <label>
            Category
            <select value={category} onchange={(e) => setParam('category', (e.currentTarget as HTMLSelectElement).value || null)}>
              <option value="">All categories</option>
              <option value="none">Not filed</option>
              {#each choices as c (c.id)}<option value={c.id}>{c.label}</option>{/each}
            </select>
          </label>
        {/if}
        {#if f.state === 'open'}<label class="check-inline"><input type="checkbox" bind:checked={f.overdue} /> Overdue</label>{/if}
        <label class="check-inline"><input type="checkbox" bind:checked={f.issues} /> With issues</label>
      </FiltersMenu>
      <SortSelect options={RUN_SORTS} label="Sort runs" value={f.sort} onchange={(v) => (f.sort = v)} />
    </div>

    {#if runs}
      <RunList
        {runs}
        {assignees}
        showProcedure
        empty={filtered ? 'No runs match.' : f.state === 'open' ? 'No open runs. Start one from a procedure.' : 'No completed runs yet.'}
      />
      {#if !runs.length && !filtered && f.state === 'open'}
        <p class="small"><a href={`/w/${id}/procedures`} onclick={navigate}>Go to procedures</a></p>
      {/if}
    {:else}
      <LoadState {error} onretry={load} />
    {/if}
  </section>
{/if}
