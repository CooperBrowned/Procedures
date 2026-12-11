<script lang="ts">
  import { onDestroy } from 'svelte';
  import { isNoAccess, workspaces, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { FORMS, inventory, leavesUnder, paramTemplates, pathOf, type ParamTemplate, type PartSummary, type TreeResponse } from '../lib/inventory/api';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import InvNav from '../lib/inventory/InvNav.svelte';
  import NewPartDialog from '../lib/inventory/NewPartDialog.svelte';
  import BundleImportDialog from '../lib/exchange/BundleImportDialog.svelte';
  import ImportDialog from '../lib/exchange/ImportDialog.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { flag, setFlag, setParam } from '../lib/urlstate';

  // PART-01, UI-07: a workspace's parts, searchable by name, any IPN, bare number or MPN, and
  // filterable by category and kind. Updates live when anyone changes a part (PART-22).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let tree = $state<TreeResponse | null>(null);
  let parts = $state<PartSummary[] | null>(null);
  let error = $state('');
  let noAccess = $state(false);
  let creating = $state(false);

  const q = $derived(router.param('q') ?? '');
  const category = $derived(router.param('category') ?? '');
  const kind = $derived((router.param('kind') ?? '') as '' | 'designed' | 'catalogue');
  const showObsolete = $derived(flag('obsolete'));
  const showVoid = $derived(flag('void'));
  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));

  // svelte-ignore state_referenced_locally
  const live = new InventoryLive(id);
  const api = $derived(inventory(id));
  onDestroy(() => live.close());

  async function loadMeta() {
    try {
      const [w, t] = await Promise.all([workspaces.get(id), inventory(id).tree()]);
      ws = w;
      tree = t;
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }

  // PART-06: the parameters parts in the chosen category are asked for, filterable here;
  // each filter lives in the URL as p:<name>.
  const templates = $derived.by((): ParamTemplate[] => {
    if (!category || !tree) return [];
    const out: ParamTemplate[] = [];
    for (const leaf of leavesUnder(tree.tree, category)) {
      for (const t of paramTemplates(tree.tree, leaf)) if (!out.some((o) => o.name.toLowerCase() === t.name.toLowerCase())) out.push(t);
    }
    return out;
  });
  const paramFilters = $derived(templates.map((t): [string, string] => [t.name, router.param(`p:${t.name}`) ?? '']).filter(([, v]) => v.trim()));

  let seq = 0;
  async function loadParts() {
    const mine = ++seq;
    try {
      const cats = category && tree ? leavesUnder(tree.tree, category) : undefined;
      const r = await api.parts({ q: q.trim() || undefined, category: cats, kind: kind || undefined, obsolete: showObsolete, void: showVoid, params: paramFilters });
      if (mine === seq) parts = r;
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }

  loadMeta();
  $effect(() => {
    void [q, category, kind, showObsolete, showVoid, tree, JSON.stringify(paramFilters)];
    const t = setTimeout(loadParts, q || paramFilters.length ? 150 : 0);
    return () => clearTimeout(t);
  });
  const off = live.on({ parts: () => loadParts(), tree: () => loadMeta() });
  onDestroy(off);

  const branches = $derived(
    tree ? tree.tree.categories.map((c) => ({ id: c.id, label: pathOf(tree!.tree, c.id).map((x) => x.name).join(' › '), prefix: tree!.info[c.id]?.prefix ?? '' })).sort((a, b) => a.prefix.localeCompare(b.prefix)) : [],
  );
  const catName = (p: PartSummary) => (tree && tree.tree.year === p.year ? (pathOf(tree.tree, p.category_id).at(-1)?.name ?? '') : '');
  const formIcon = (f: string) => FORMS.find((x) => x.value === f)?.icon ?? '#';

  // TRC-05/06/07
  // Home's Get started links here with ?import=1.
  let importing = $state(router.param('import') === '1');
  let importingBundle = $state(false);
  function exportCsv() {
    const cats = category && tree ? leavesUnder(tree.tree, category) : undefined;
    const a = document.createElement('a');
    a.href = api.partsCsvUrl({ q: q.trim() || undefined, category: cats, kind: kind || undefined, obsolete: showObsolete, void: showVoid, params: paramFilters });
    a.download = 'parts.csv';
    document.body.appendChild(a);
    a.click();
    a.remove();
  }
</script>

{#if noAccess}
  <section class="stack">
    <PageHeader title="No access" />
    <p>You’re not a member of this workspace, or it doesn’t exist.</p>
    <p><a href="/w" onclick={navigate}>Your workspaces</a></p>
  </section>
{:else if ws && tree}
  <section class="stack">
    <PageHeader title="Parts">
      {#snippet meta()}
        {tree!.tree.categories.length} categories · year {String(tree!.tree.year).padStart(2, '0')}
        {#if live.status !== 'online'}<span class="tag tag-warn">{live.status === 'connecting' ? 'Connecting…' : 'Offline: inventory needs a connection'}</span>{/if}
      {/snippet}
      {#snippet actions()}
        {#if canEdit}<button class="button primary" onclick={() => (creating = true)}>New part</button>{/if}
        <Menu
          items={[
            { label: 'Categories & part numbers', onselect: () => router.go(`/w/${id}/categories`) },
            { label: 'Export this list as CSV', onselect: exportCsv },
            { label: 'Import from CSV…', onselect: () => (importing = true), hidden: !canEdit },
            { label: 'Import a part bundle…', onselect: () => (importingBundle = true), hidden: !canEdit },
          ]}
        />
      {/snippet}
    </PageHeader>
    <InvNav workspaceId={id} current="parts" />
    <ImportDialog bind:open={importing} workspaceId={id} tree={tree} ondone={loadParts} />
    <BundleImportDialog bind:open={importingBundle} workspaceId={id} tree={tree} />

    <div class="row wrap">
      <input class="grow" type="search" aria-label="Search parts" placeholder="Name, part number, MPN…" value={q} oninput={(e) => setParam('q', (e.currentTarget as HTMLInputElement).value || null)} />
      <select aria-label="Category" value={category} onchange={(e) => setParam('category', (e.currentTarget as HTMLSelectElement).value || null)}>
        <option value="">All categories</option>
        {#each branches as b (b.id)}<option value={b.id}>{b.prefix} — {b.label}</option>{/each}
      </select>
      <select aria-label="Kind" value={kind} onchange={(e) => setParam('kind', (e.currentTarget as HTMLSelectElement).value || null)}>
        <option value="">Designed & catalogue</option>
        <option value="designed">Designed</option>
        <option value="catalogue">Catalogue</option>
      </select>
      <label class="chip-toggle"><input type="checkbox" checked={showObsolete} onchange={(e) => setFlag('obsolete', (e.currentTarget as HTMLInputElement).checked)} /> Obsolete</label>
      <label class="chip-toggle"><input type="checkbox" checked={showVoid} onchange={(e) => setFlag('void', (e.currentTarget as HTMLInputElement).checked)} /> Void</label>
    </div>
    {#if templates.length}
      <details class="param-filters" open={paramFilters.length > 0}>
        <summary>Filter by parameter{paramFilters.length ? ` (${paramFilters.length})` : ''}</summary>
        <p class="small muted">A number matches equal values; <span class="mono">10..100</span> is a range (either end may be left off); text matches anywhere in the value.</p>
        <div class="field-grid">
          {#each templates as t (t.name)}
            <label>
              {t.name}{t.unit ? ` (${t.unit})` : ''}
              <input value={router.param(`p:${t.name}`) ?? ''} placeholder="Any" oninput={(e) => setParam(`p:${t.name}`, (e.currentTarget as HTMLInputElement).value || null)} />
            </label>
          {/each}
        </div>
      </details>
    {/if}

    {#if parts === null}
      <LoadState {error} onretry={loadParts} />
    {:else if parts.length === 0}
      <!-- Empty states lead somewhere (docs/ui-flows/parts/set-up-categories.md). -->
      <div class="card empty stack">
        {#if q || category || kind || paramFilters.length}
          <p class="muted">No parts match.</p>
        {:else if !tree.tree.categories.length}
          <p class="muted">No parts yet. Every part number includes its category’s code, so categories come first.</p>
          {#if ws!.role === 'admin' && !ws!.archived}
            <div class="row"><a class="button primary" href={`/w/${id}/categories`} onclick={navigate}>Set up categories</a></div>
          {:else}
            <p class="muted small">An admin of this workspace sets them up.</p>
          {/if}
        {:else}
          <p class="muted">No parts yet.</p>
          {#if canEdit}
            <div class="row wrap">
              <button class="button primary" onclick={() => (creating = true)}>New part</button>
              <button class="button" onclick={() => (importing = true)}>Import from CSV</button>
            </div>
          {/if}
        {/if}
      </div>
    {:else}
      <ul class="items card" aria-label="Parts">
        {#each parts as p (p.id)}
          <li>
            <a class="item" href={`/w/${id}/parts/${p.id}`} onclick={navigate}>
              <span class="item-icon" aria-hidden="true" title={p.form}>{formIcon(p.form)}</span>
              <span class="item-text">
                <span class="item-title-line">
                  <span class="item-name">{p.name}</span>
                  {#if p.void}<span class="tag tag-warn">Void</span>{:else if p.obsolete}<span class="tag tag-muted">Obsolete</span>{/if}
                  {#if p.is_mix}<span class="tag">Mix</span>{/if}
                  {#if p.kind === 'designed' && !p.released}<span class="tag tag-draft">Draft</span>{/if}
                </span>
                <span class="item-meta"><span class="mono">{p.ipn}</span>{#if catName(p)}{' · '}{catName(p)}{/if}</span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
      {#if parts.length >= 200}<p class="small muted">Showing the newest 200. Search or filter to narrow it down.</p>{/if}
    {/if}
  </section>

  <NewPartDialog bind:open={creating} workspaceId={id} {tree} {category} />
{:else}
  <LoadState {error} onretry={loadMeta} />
{/if}
