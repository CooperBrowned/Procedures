<script lang="ts">
  import { isNoAccess, workspaces, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import IpnDecoder from '../lib/inventory/IpnDecoder.svelte';
  import { childrenOf, inventory, type Category, type Settings, type TreeResponse } from '../lib/inventory/api';
  import { navigate, router } from '../lib/router.svelte';
  import { confirmAction, feedback } from '../lib/ui/feedback.svelte';
  import { setParam } from '../lib/urlstate';

  // IPN-01..11: the part-number scheme and each year's category tree. Admins edit; a category
  // with parts filed under it is frozen (its code, and adding children), but can be renamed.
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let settings = $state<Settings | null>(null);
  let tree = $state<TreeResponse | null>(null);
  let error = $state('');
  let noAccess = $state(false);
  // The admin's working copy, saved with one PUT (IPN-06 checks the whole edit).
  let cats = $state<Category[]>([]);
  let widths = $state('');
  let saveError = $state('');
  let busy = $state(false);
  // PART-06: which category's parameter templates are open for editing.
  let paramsOpen = $state<string | null>(null);

  // svelte-ignore state_referenced_locally
  const api = inventory(id);
  const yearParam = $derived(router.param('year'));
  const isAdmin = $derived(ws?.role === 'admin' && !ws.archived);
  const editable = $derived(isAdmin && !!tree?.current);
  // Unsaved edits ask before you leave (docs/ui-flows/parts/set-up-categories.md).
  $effect(() => {
    router.unsaved = dirty ? 'Your category changes aren’t saved yet.' : null;
    return () => (router.unsaved = null);
  });
  const dirty = $derived(!!tree && (JSON.stringify(cats) !== JSON.stringify(tree.tree.categories) || widths !== tree.tree.level_widths.join(', ')));
  const anyUsed = $derived(!!tree && Object.keys(tree.used).length > 0);

  async function load() {
    try {
      const [w, s, t] = await Promise.all([workspaces.get(id), api.settings(), api.tree(yearParam ? Number(yearParam) : undefined)]);
      ws = w;
      settings = s;
      tree = t;
      cats = t.tree.categories.map((c) => ({ ...c }));
      widths = t.tree.level_widths.join(', ');
      error = saveError = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    void yearParam;
    load();
  });

  const depth = (c: Category): number => (c.parent_id ? 1 + depth(cats.find((x) => x.id === c.parent_id)!) : 0);
  const levelWidths = $derived(widths.split(/[,\s]+/).filter(Boolean).map(Number));
  const working = $derived({ year: tree?.tree.year ?? 0, level_widths: levelWidths, categories: cats });

  function add(parent: string | null) {
    cats.push({ id: crypto.randomUUID(), parent_id: parent, code: '', name: '' });
    queueMicrotask(() => document.querySelector<HTMLInputElement>('.cat-row:last-of-type input')?.focus());
  }
  function remove(c: Category) {
    const ids = new Set([c.id]);
    let grew = true;
    while (grew) {
      grew = false;
      for (const x of cats) if (x.parent_id && ids.has(x.parent_id) && !ids.has(x.id)) ids.add(x.id), (grew = true);
    }
    cats = cats.filter((x) => !ids.has(x.id));
  }

  function normalise(c: Category): Category {
    const params = (c.params ?? []).map((t) => ({ name: t.name.trim(), unit: t.unit?.trim() || null })).filter((t) => t.name);
    const { params: _, ...rest } = c;
    return { ...rest, code: c.code.trim().toUpperCase(), name: c.name.trim(), ...(params.length ? { params } : {}) };
  }

  async function save() {
    busy = true;
    saveError = '';
    try {
      await api.saveTree({ level_widths: levelWidths, categories: cats.map(normalise) });
      feedback.toast('Categories saved');
      await load();
    } catch (e) {
      saveError = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  let scheme = $state({ designed_letter: '', catalogue_letter: '', number_width: 5 });
  $effect(() => {
    if (settings) scheme = { ...settings.scheme };
  });
  async function saveScheme(e: SubmitEvent) {
    e.preventDefault();
    try {
      await api.setScheme(scheme);
      feedback.toast('Part number format saved');
      await load();
    } catch (err) {
      feedback.toast(err instanceof Error ? err.message : String(err), 'error');
    }
  }

  // Filled in with next year (a value, not a placeholder), so it's one tap.
  let newYear = $state('');
  $effect(() => {
    if (settings && !newYear) newYear = String(settings.year + 1);
  });
  async function startYear(e: SubmitEvent) {
    e.preventDefault();
    if (!settings) return;
    const y = Number(newYear);
    const ok = await confirmAction({
      title: `Start year ${String(y).padStart(2, '0')}?`,
      message: `New parts and revisions get the ${String(y).padStart(2, '0')} stamp. This year’s categories are copied to the new year, and the ${String(settings.year).padStart(2, '0')} tree becomes read-only. Existing part numbers don’t change. This can’t be undone.`,
      confirmLabel: 'Start new year',
    });
    if (!ok) return;
    try {
      await api.newYear(y);
      newYear = '';
      setParam('year', null);
      await load();
    } catch (err) {
      feedback.toast(err instanceof Error ? err.message : String(err), 'error');
    }
  }
</script>

{#snippet branch(parent: string | null)}
  {#each childrenOf(working, parent) as c (c.id)}
    {@const used = tree?.used[c.id] ?? 0}
    {@const info = tree?.info[c.id]}
    <li class="cat-row" style={`--depth:${depth(c)}`}>
      <div class="row wrap">
        {#if editable}
          <span class="row cat-main">
          <input class="cat-code mono" aria-label="Code" bind:value={c.code} maxlength={levelWidths[depth(c)] ?? 3} readonly={used > 0} title={used > 0 ? 'Parts are filed here, so its code is fixed' : `${levelWidths[depth(c)] ?? '?'} characters`} />
          <input class="grow" aria-label="Name" bind:value={c.name} maxlength="100" placeholder="Name" />
          </span>
          {#if depth(c) + 1 < levelWidths.length && !used}<button class="button small" onclick={() => add(c.id)}>Add sub-category</button>{/if}
          <button class="button small" aria-expanded={paramsOpen === c.id} onclick={() => (paramsOpen = paramsOpen === c.id ? null : c.id)}>Parameters{c.params?.length ? ` (${c.params.length})` : ''}</button>
          {#if !used && !childrenOf(working, c.id).some((k) => tree?.used[k.id])}<button class="button icon" aria-label={`Remove ${c.name || 'category'}`} onclick={() => remove(c)}>×</button>{/if}
        {:else}
          <span class="cat-code mono">{c.code}</span>
          <span class="grow">{c.name}</span>
          {#if c.params?.length}<span class="small muted">Asks for {c.params.map((p) => (p.unit ? `${p.name} (${p.unit})` : p.name)).join(', ')}</span>{/if}
        {/if}
        {#if info?.leaf && info.next_designed && !dirty}<span class="small muted mono" title="Next part numbers here">{info.next_designed} · {info.next_catalogue}</span>{/if}
        {#if used}<span class="tag">{used} part{used === 1 ? '' : 's'}</span>{/if}
      </div>
      {#if editable && paramsOpen === c.id}
        <div class="card stack-tight param-templates">
          <p class="small muted">Parts created in {c.name || 'this category'} or below are asked for these. Changing them doesn’t touch existing parts.</p>
          {#each c.params ?? [] as t, i (i)}
            <div class="row">
              <input class="grow" aria-label={`Parameter ${i + 1} name`} placeholder="Name, e.g. Voltage" bind:value={t.name} maxlength="100" />
              <input class="short" aria-label={`Parameter ${i + 1} unit`} placeholder="Unit" bind:value={t.unit} maxlength="20" />
              <button class="button icon" aria-label={`Remove parameter ${t.name || i + 1}`} onclick={() => (c.params = c.params!.filter((_, j) => j !== i))}>×</button>
            </div>
          {/each}
          <div><button class="button small" disabled={(c.params?.length ?? 0) >= 50} onclick={() => (c.params = [...(c.params ?? []), { name: '', unit: '' }])}>Add parameter</button></div>
        </div>
      {/if}
      <ul class="cat-tree">{@render branch(c.id)}</ul>
    </li>
  {/each}
{/snippet}

{#if noAccess}
  <section class="stack">
    <PageHeader title="No access" />
    <p>You’re not a member of this workspace, or it doesn’t exist.</p>
  </section>
{:else if ws && tree && settings}
  <section class="stack">
    <PageHeader title="Categories & part numbers">
      {#snippet crumbs()}
        <nav class="crumbs small" aria-label="Location">
          <a href={`/w/${id}/parts`} onclick={navigate}>Parts</a>
        </nav>
      {/snippet}
      {#snippet meta()}
        Part numbers look like <span class="mono">{settings!.scheme.designed_letter}{String(settings!.year).padStart(2, '0')}LAV_{'1'.padStart(settings!.scheme.number_width, '0')}_A</span>: kind, year, category codes, number, revision.
        {settings!.parts} of {settings!.max_number.toLocaleString()} numbers used.
      {/snippet}
    </PageHeader>

    <div class="row wrap">
      <h2 class="grow">Year {String(tree.tree.year).padStart(2, '0')}{tree.archived ? ' (read-only)' : ''}</h2>
      {#if settings.years.length > 1}
        <select aria-label="Year" value={String(tree.tree.year)} onchange={(e) => setParam('year', (e.currentTarget as HTMLSelectElement).value === String(settings!.year) ? null : (e.currentTarget as HTMLSelectElement).value)}>
          {#each settings.years as y (y.year)}<option value={String(y.year)}>{String(y.year).padStart(2, '0')}{y.archived ? ' (archived)' : ' (current)'}</option>{/each}
        </select>
      {/if}
    </div>
    {#if !isAdmin}<p class="small muted">Only workspace admins can change categories.</p>{/if}

    {#if editable}
      <label class="small">
        Code length per level
        <input class="mono short" bind:value={widths} readonly={anyUsed} aria-describedby="widths-help" />
        <span id="widths-help" class="muted">{anyUsed ? 'Fixed: parts are filed this year.' : 'e.g. “1, 2”: one letter for the top level, two for the next.'}</span>
      </label>
    {/if}

    {#if cats.length === 0}
      <p class="card empty muted">{editable ? 'No categories yet. Add a top-level one to start, e.g. L for Launch vehicle.' : 'No categories.'}</p>
    {:else}
      <ul class="cat-tree card">{@render branch(null)}</ul>
    {/if}
    {#if editable}
      <div class="row wrap">
        <button class="button" onclick={() => add(null)}>Add top-level category</button>
        <span class="grow"></span>
        {#if dirty}<button class="button" onclick={load}>Discard</button>{/if}
        <button class="button primary" disabled={!dirty || busy} onclick={save}>Save categories</button>
      </div>
      {#if saveError}<p class="error" role="alert">{saveError}</p>{/if}
    {/if}

    <h2>How to read our part numbers</h2>
    <IpnDecoder scheme={settings.scheme} tree={tree.tree} workspaceName={ws.personal ? 'Personal' : ws.name} />

    {#if isAdmin}
      <h2>Part number format</h2>
      <form class="card stack" onsubmit={saveScheme}>
        <div class="row wrap">
          <label>Designed letter <input class="mono short" bind:value={scheme.designed_letter} maxlength="1" disabled={settings.parts > 0} /></label>
          <label>Catalogue letter <input class="mono short" bind:value={scheme.catalogue_letter} maxlength="1" disabled={settings.parts > 0} /></label>
          <label>Number digits <input class="short" type="number" min="4" max="6" bind:value={scheme.number_width} disabled={settings.parts > 0} /></label>
        </div>
        {#if settings.parts > 0}<p class="small muted">Fixed once the first part exists.</p>{:else}<div class="row"><button class="button">Save format</button></div>{/if}
      </form>

      <h2>Year stamp</h2>
      <form class="card stack" onsubmit={startYear}>
        <p class="small">New parts get <strong>{String(settings.year).padStart(2, '0')}</strong>. Start a new year when you want new part numbers to show it; the categories are copied over.</p>
        <div class="row wrap">
          <label>New year <input class="short" type="number" min={settings.year + 1} max="99" bind:value={newYear} /></label>
          <button class="button" disabled={!newYear || Number(newYear) <= settings.year}>Start new year</button>
        </div>
      </form>
    {/if}
  </section>
{:else}
  <LoadState {error} onretry={load} />
{/if}
