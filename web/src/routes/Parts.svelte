<script lang="ts">
  import Icon from '../lib/components/Icon.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import { onDestroy } from 'svelte';
  import { isNoAccess, workspaces, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { FORMS, inventory, leavesUnder, PART_SORTS, paramTemplates, pathOf, type ParamTemplate, type PartSummary, type TreeResponse } from '../lib/inventory/api';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import NewPartDialog from '../lib/inventory/NewPartDialog.svelte';
  import BundleImportDialog from '../lib/exchange/BundleImportDialog.svelte';
  import ImportDialog from '../lib/exchange/ImportDialog.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { flag, setFlag, setParam } from '../lib/urlstate';
  import { recentOpenedParts } from '../lib/inventory/remember';
  import { childrenOf } from '../lib/inventory/api';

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
  const kind = $derived((router.param('kind') ?? '') as '' | 'designed' | 'recipe' | 'catalogue' | 'raw');
  const showObsolete = $derived(flag('obsolete'));
  const showVoid = $derived(flag('void'));
  const sort = $derived(router.param('sort') ?? '');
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
      const r = await api.parts({ q: q.trim() || undefined, category: cats, kind: kind || undefined, obsolete: showObsolete, void: showVoid, params: paramFilters, sort: sort || undefined });
      if (mine === seq) parts = r;
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }

  loadMeta();
  $effect(() => {
    void [q, category, kind, showObsolete, showVoid, sort, tree, JSON.stringify(paramFilters)];
    const t = setTimeout(loadParts, q || paramFilters.length ? 150 : 0);
    return () => clearTimeout(t);
  });
  const off = live.on({ parts: () => loadParts(), tree: () => loadMeta() });
  onDestroy(off);

  const branches = $derived(
    tree ? tree.tree.categories.map((c) => ({ id: c.id, label: pathOf(tree!.tree, c.id).map((x) => x.name).join(' › '), prefix: tree!.info[c.id]?.prefix ?? '' })).sort((a, b) => a.prefix.localeCompare(b.prefix)) : [],
  );
  // Browse (find-a-part.md): with nothing typed, the categories under the current one come first
  // as drill-down rows, with breadcrumbs back up. Search ignores the drill-down position's rows.
  const crumbs = $derived(tree && category ? pathOf(tree.tree, category) : []);
  const subcats = $derived(
    tree && !q.trim() && kind !== 'raw'
      ? childrenOf(tree.tree, category || null).map((c) => ({
          id: c.id,
          name: c.name,
          prefix: tree!.info[c.id]?.prefix ?? '',
          count: leavesUnder(tree!.tree, c.id).reduce((t, l) => t + (tree!.used[l] ?? 0), 0),
        }))
      : [],
  );
  const recent = $derived(!q.trim() && !category && kind !== 'raw' ? recentOpenedParts(id) : []);
  const filterCount = $derived((kind ? 1 : 0) + (showObsolete ? 1 : 0) + (showVoid ? 1 : 0));
  // Desktop: the search box has focus (a phone keyboard would cover the list).
  function autofocusFine(el: HTMLInputElement) {
    if (matchMedia('(pointer: fine)').matches && !router.param('q')) el.focus();
  }

  const catName = (p: PartSummary) => (tree && tree.tree.year === p.year ? (pathOf(tree.tree, p.category_id).at(-1)?.name ?? '') : '');
  const formIcon = (f: string) => FORMS.find((x) => x.value === f)?.icon ?? 'count';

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
    <ImportDialog bind:open={importing} workspaceId={id} tree={tree} ondone={loadParts} />
    <BundleImportDialog bind:open={importingBundle} workspaceId={id} tree={tree} />

    <div class="row wrap">
      <input class="grow" type="search" aria-label="Search parts" placeholder="Name, part number, MPN…" value={q} use:autofocusFine oninput={(e) => setParam('q', (e.currentTarget as HTMLInputElement).value || null)} />
      <details class="filters-menu">
        <summary class="button">Filters{filterCount ? ` (${filterCount})` : ''}</summary>
        <div class="filters-panel stack-tight">
          <label>
            Category
            <select value={category} onchange={(e) => setParam('category', (e.currentTarget as HTMLSelectElement).value || null)}>
              <option value="">All categories</option>
              {#each branches as b (b.id)}<option value={b.id}>{b.prefix} — {b.label}</option>{/each}
            </select>
          </label>
          <label>
            Kind
            <select value={kind} onchange={(e) => setParam('kind', (e.currentTarget as HTMLSelectElement).value || null)}>
              <option value="">All kinds</option>
              <option value="designed">Designed</option>
              <option value="catalogue">Catalogue</option>
              <option value="raw">Raw material</option>
              <option value="recipe">Recipe</option>
            </select>
          </label>
          <label class="check-inline"><input type="checkbox" checked={showObsolete} onchange={(e) => setFlag('obsolete', (e.currentTarget as HTMLInputElement).checked)} /> Show obsolete</label>
          <label class="check-inline"><input type="checkbox" checked={showVoid} onchange={(e) => setFlag('void', (e.currentTarget as HTMLInputElement).checked)} /> Show void</label>
        </div>
      </details>
      <SortSelect options={PART_SORTS} label="Sort parts" value={sort} onchange={(v) => setParam('sort', v)} />
    </div>

    {#if kind === 'raw' && !category}
      <nav class="crumbs small" aria-label="Category">
        <a href={`/w/${id}/parts`} onclick={(e) => { e.preventDefault(); setParam('kind', null, { push: true }); }}>All parts</a>
        <span aria-hidden="true">›</span>
        <span aria-current="page">Materials</span>
      </nav>
    {/if}
    {#if crumbs.length}
      <nav class="crumbs small" aria-label="Category">
        <a href={`/w/${id}/parts`} onclick={(e) => { e.preventDefault(); setParam('category', null, { push: true }); }}>All parts</a>
        {#each crumbs as c, i (c.id)}
          <span aria-hidden="true">›</span>
          {#if i === crumbs.length - 1}<span aria-current="page">{c.name}</span>
          {:else}<a href={`/w/${id}/parts?category=${c.id}`} onclick={(e) => { e.preventDefault(); setParam('category', c.id, { push: true }); }}>{c.name}</a>{/if}
        {/each}
      </nav>
    {/if}

    {#if subcats.length}
      <ul class="items card" aria-label="Categories">
        {#each subcats as c (c.id)}
          <li>
            <a class="item" href={`/w/${id}/parts?category=${c.id}`} onclick={(e) => { e.preventDefault(); setParam('category', c.id, { push: true }); }}>
              <span class="item-icon mono" aria-hidden="true">{c.prefix.split('-').at(-1)}</span>
              <span class="item-text">
                <span class="item-name">{c.name}</span>
                <span class="item-meta">{c.count} part{c.count === 1 ? '' : 's'}</span>
              </span>
              <span class="chevron" aria-hidden="true">›</span>
            </a>
          </li>
        {/each}
        {#if !category && tree}
          <!-- RAW-12: materials have no category; they get a row of their own, marked by shape rather than a code. -->
          <li>
            <a class="item" href={`/w/${id}/parts?kind=raw`} data-testid="materials-row" onclick={(e) => { e.preventDefault(); setParam('kind', 'raw', { push: true }); }}>
              <span class="item-icon is-material" aria-hidden="true"><Icon name="block" size={18} /></span>
              <span class="item-text">
                <span class="item-name">Materials</span>
                <span class="item-meta">{tree.materials} material{tree.materials === 1 ? '' : 's'} · stock you cut parts from</span>
              </span>
              <span class="chevron" aria-hidden="true">›</span>
            </a>
          </li>
        {/if}
      </ul>
    {/if}

    {#if recent.length}
      <div class="stack-tight">
        <h2 class="section-label">Recently opened</h2>
        <div class="pick-chips">
          {#each recent as r (r.id)}<a class="pick-chip" href={`/w/${id}/parts/${r.id}`} onclick={navigate}>{r.name} <span class="mono muted">{r.ipn}</span></a>{/each}
        </div>
      </div>
    {/if}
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
      {#if subcats.length || recent.length}<h2 class="section-label">{category ? `In ${crumbs.at(-1)?.name ?? 'this category'}` : 'All parts'}</h2>{/if}
      <ul class="items card" aria-label="Parts">
        {#each parts as p (p.id)}
          <li>
            <a class="item" href={`/w/${id}/parts/${p.id}`} onclick={navigate}>
              <span class="item-icon" class:is-material={!!p.shape} aria-hidden="true" title={p.shape ?? p.form}><Icon name={p.shape ?? formIcon(p.form)} size={18} /></span>
              <span class="item-text">
                <span class="item-title-line">
                  <span class="item-name">{p.name}</span>
                  {#if p.void}<span class="tag tag-warn">Void</span>{:else if p.obsolete}<span class="tag tag-muted">Obsolete</span>{/if}
                  {#if p.is_mix}<span class="tag">Recipe</span>{/if}
                  {#if p.kind === 'designed' && !p.released}<span class="tag tag-draft">Draft</span>{/if}
                </span>
                <span class="item-meta"><span class="mono">{p.ipn}</span>{#if p.category_code}<span class="mono" data-testid="part-category">{' · '}{p.category_code}</span>{/if}{#if catName(p)}{' '}{catName(p)}{/if}</span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
      {#if parts.length >= 200}<p class="small muted">Showing the first 200. Search or filter to narrow it down.</p>{/if}
    {/if}
  </section>

  <NewPartDialog bind:open={creating} workspaceId={id} {tree} {category} />
{:else}
  <LoadState {error} onretry={loadMeta} />
{/if}
