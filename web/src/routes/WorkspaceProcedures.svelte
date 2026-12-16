<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import NewProcedureDialog from '../lib/components/NewProcedureDialog.svelte';
  import { isNoAccess, PROC_SORTS, workspaces, type WorkspaceDetail } from '../lib/api';
  import ImportDialog from '../lib/components/ImportDialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import ItemList from '../lib/components/ItemList.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import { childrenOf, pathOf, under, type TreeResponse } from '../lib/inventory/api';
  import { categoryPath, categoryTree } from '../lib/inventory/categories';
  import { navigate, router } from '../lib/router.svelte';
  import { flag, setFlag, setParam } from '../lib/urlstate';

  // The Procedures tab (docs/ui-flows/navigation.md §3): the workspace's procedures, searchable by
  // title (UI-07) and browsed by the categories they're filed under (PROC-03), like Parts. Its
  // members see everything in it at their workspace role (WS-04).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let tree = $state<TreeResponse | null>(null);
  let error = $state('');
  let noAccess = $state(false);
  const q = $derived(router.param('q') ?? '');
  // A category's id, or "none" for what isn't filed.
  const category = $derived(router.param('category') ?? '');
  const showInactive = $derived(flag('inactive'));
  const sort = $derived(router.param('sort') ?? '');
  const dialogs = $state({ procedure: false, import: false });

  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));

  let seq = 0;
  async function load() {
    const mine = ++seq;
    try {
      const cats = category === 'none' ? 'none' : category && tree ? under(tree.tree, category) : category ? [category] : undefined;
      const w = await workspaces.get(id, { q, category: cats, showInactive, sort });
      if (mine !== seq) return;
      ws = w;
      error = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    categoryTree(id, true).then((t) => (tree = t));
  });
  $effect(() => {
    void [q, category, showInactive, sort, tree];
    const t = setTimeout(() => savedFirst(load), q ? 150 : 0);
    return () => clearTimeout(t);
  });

  // Browse: with nothing typed, the categories under the current one come first as rows to drill
  // into, with how many procedures are filed in each (and under it), and breadcrumbs back up.
  const filedCategory = $derived(category && category !== 'none' ? category : '');
  const crumbs = $derived(tree && filedCategory ? pathOf(tree.tree, filedCategory) : []);
  const count = (catId: string) => (tree && ws ? under(tree.tree, catId).reduce((t, c) => t + (ws!.counts[c] ?? 0), 0) : 0);
  const subcats = $derived(
    tree && ws && !q.trim() && category !== 'none'
      ? childrenOf(tree.tree, filedCategory || null).map((c) => ({ id: c.id, name: c.name, prefix: tree!.info[c.id]?.prefix ?? '', count: count(c.id) }))
      : [],
  );
  const unfiled = $derived(ws?.counts[''] ?? 0);
  const showUnfiledRow = $derived(!!tree?.tree.categories.length && !filedCategory && !q.trim() && category !== 'none' && unfiled > 0);
  // Each row names its category, unless it's the one being browsed.
  const catName = (c: string | null) => (!c || c === filedCategory ? '' : (categoryPath(tree, c).split(' › ').at(-1) ?? ''));
  const heading = $derived(category === 'none' ? 'Not filed' : filedCategory ? `In ${crumbs.at(-1)?.name ?? 'this category'}` : 'All procedures');
  const go = (cat: string | null) => setParam('category', cat, { push: true });

  // Desktop: the search box has focus (a phone keyboard would cover the list).
  function autofocusFine(el: HTMLInputElement) {
    if (matchMedia('(pointer: fine)').matches && !router.param('q')) el.focus();
  }
</script>

{#if noAccess}
  <section class="stack">
    <PageHeader title="No access" />
    <p>You’re not a member of this workspace, or it doesn’t exist. Ask one of its admins to add you or send you an invite link.</p>
    <p><a href="/w" onclick={navigate}>Your workspaces</a></p>
  </section>
{:else if ws}
  <section class="stack">
    <PageHeader title="Procedures">
      {#snippet actions()}
        {#if canEdit}<button class="button primary" aria-label="New procedure" onclick={() => (dialogs.procedure = true)}><span class="label-long">New procedure</span><span class="label-short">New</span></button>{/if}
        <Menu
          items={[
            { label: 'Import procedure…', onselect: () => (dialogs.import = true), hidden: !canEdit },
            { label: 'Categories', onselect: () => router.go(`/w/${id}/categories`) },
            { label: 'Show inactive', current: showInactive, divider: true, onselect: () => setFlag('inactive', !showInactive) },
          ]}
        />
      {/snippet}
    </PageHeader>

    {#if ws.archived}
      <p class="notice small">This workspace is archived, so everything in it is read-only.</p>
    {/if}

    <div class="row wrap toolbar">
      <input class="grow" type="search" aria-label="Search procedures" placeholder="Search procedures" value={q} use:autofocusFine oninput={(e) => setParam('q', (e.currentTarget as HTMLInputElement).value || null)} />
      <SortSelect options={PROC_SORTS} label="Sort procedures" value={sort} onchange={(v) => setParam('sort', v)} />
    </div>

    {#if crumbs.length || category === 'none'}
      <nav class="crumbs small" aria-label="Category">
        <a href={`/w/${id}/procedures`} onclick={(e) => { e.preventDefault(); go(null); }}>All procedures</a>
        {#if category === 'none'}
          <span aria-hidden="true">›</span><span aria-current="page">Not filed</span>
        {/if}
        {#each crumbs as c, i (c.id)}
          <span aria-hidden="true">›</span>
          {#if i === crumbs.length - 1}<span aria-current="page">{c.name}</span>
          {:else}<a href={`/w/${id}/procedures?category=${c.id}`} onclick={(e) => { e.preventDefault(); go(c.id); }}>{c.name}</a>{/if}
        {/each}
      </nav>
    {/if}

    {#if subcats.length || showUnfiledRow}
      <ul class="items card" aria-label="Categories">
        {#each subcats as c (c.id)}
          <li>
            <a class="item" href={`/w/${id}/procedures?category=${c.id}`} onclick={(e) => { e.preventDefault(); go(c.id); }}>
              <span class="item-icon mono" aria-hidden="true">{c.prefix.split('-').at(-1)}</span>
              <span class="item-text">
                <span class="item-name">{c.name}</span>
                <span class="item-meta">{c.count} procedure{c.count === 1 ? '' : 's'}</span>
              </span>
              <span class="chevron" aria-hidden="true">›</span>
            </a>
          </li>
        {/each}
        {#if showUnfiledRow}
          <li>
            <a class="item" href={`/w/${id}/procedures?category=none`} onclick={(e) => { e.preventDefault(); go('none'); }}>
              <span class="item-icon" aria-hidden="true"><Icon name="procedures" size={18} /></span>
              <span class="item-text">
                <span class="item-name">Not filed</span>
                <span class="item-meta">{unfiled} procedure{unfiled === 1 ? '' : 's'} without a category</span>
              </span>
              <span class="chevron" aria-hidden="true">›</span>
            </a>
          </li>
        {/if}
      </ul>
      <h2 class="section-label">{heading}</h2>
    {/if}

    <ItemList
      procedures={ws.procedures}
      category={catName}
      empty={q || category ? 'No procedures match.' : canEdit ? 'No procedures yet. New procedure writes the first one.' : 'No procedures yet.'}
    />
  </section>

  <NewProcedureDialog bind:open={dialogs.procedure} workspaceId={id} categoryId={filedCategory || (category === 'none' ? null : undefined)} />
  <ImportDialog bind:open={dialogs.import} workspaceId={id} categoryId={filedCategory || null} />
{:else}
  <LoadState {error} onretry={load} />
{/if}
