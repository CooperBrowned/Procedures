<script lang="ts">
  import { isNoAccess, workspaces, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import Menu from '../lib/components/Menu.svelte';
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
  // The tree as stored. Each change (a dialog's Save, a removal) is sent as the whole tree in one
  // PUT, so the server checks it all at once (IPN-06) and nothing waits unsaved on the page.
  const cats = $derived(tree?.tree.categories ?? []);
  let widths = $state('');
  let busy = $state(false);
  // Which categories show their sub-categories. Closed by default: a big tree reads as its top level.
  let openIds = $state<Set<string>>(new Set());

  // svelte-ignore state_referenced_locally
  const api = inventory(id);
  const yearParam = $derived(router.param('year'));
  const isAdmin = $derived(ws?.role === 'admin' && !ws.archived);
  const editable = $derived(isAdmin && !!tree?.current);

  async function load() {
    try {
      const [w, s, t] = await Promise.all([workspaces.get(id), api.settings(), api.tree(yearParam ? Number(yearParam) : undefined)]);
      ws = w;
      settings = s;
      tree = t;
      widths = t.tree.level_widths.join(', ');
      error = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    void yearParam;
    load();
  });

  const byId = $derived(new Map(cats.map((c) => [c.id, c])));
  const depth = (c: Category): number => (c.parent_id && byId.get(c.parent_id) ? 1 + depth(byId.get(c.parent_id)!) : 0);
  const levelWidths = $derived((tree?.tree.level_widths ?? []).slice());
  const kids = (parent: string | null) => childrenOf({ year: tree?.tree.year ?? 0, level_widths: levelWidths, categories: cats }, parent);
  // Parts filed here or anywhere below.
  const total = (cid: string): number => (tree?.used[cid] ?? 0) + kids(cid).reduce((n, k) => n + total(k.id), 0);
  // IPN-06: a code that part numbers already contain can't change: the categories parts are
  // filed in and every category above them. (The server refuses it too.)
  const frozen = $derived.by(() => {
    const out = new Set<string>();
    for (const cid of Object.keys(tree?.used ?? {})) {
      for (let c = byId.get(cid); c; c = c.parent_id ? byId.get(c.parent_id) : undefined) out.add(c.id);
    }
    return out;
  });
  const prefix = (cid: string) => tree?.info[cid]?.prefix ?? '';
  // IPN-06: a level's code length is fixed down to the deepest level parts are filed at this year;
  // levels below that (or a new one) can still change. (The server refuses it too.)
  const fixedLevels = $derived(Math.max(0, ...Object.keys(tree?.used ?? {}).map((cid) => (byId.get(cid) ? depth(byId.get(cid)!) + 1 : 0))));

  function toggle(cid: string) {
    const next = new Set(openIds);
    if (next.has(cid)) next.delete(cid);
    else next.add(cid);
    openIds = next;
  }
  const allParents = $derived(cats.filter((c) => kids(c.id).length).map((c) => c.id));
  const allOpen = $derived(allParents.length > 0 && allParents.every((x) => openIds.has(x)));

  function normalise(c: Category): Category {
    const params = (c.params ?? []).map((t) => ({ name: t.name.trim(), unit: t.unit?.trim() || null, ...(t.required ? { required: true } : {}) })).filter((t) => t.name);
    const { params: _, ...rest } = c;
    return { ...rest, code: c.code.trim().toUpperCase(), name: c.name.trim(), ...(params.length ? { params } : {}) };
  }

  /** Save the whole tree with `next` as its categories; returns an error message, or '' on success. */
  async function saveCats(next: Category[], level_widths = levelWidths): Promise<string> {
    busy = true;
    try {
      await api.saveTree({ level_widths, categories: next.map(normalise) });
      await load();
      return '';
    } catch (e) {
      return e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  // One dialog adds or edits a category: code and name.
  let editing = $state<{ open: boolean; id: string | null; parent: string | null; code: string; name: string; error: string }>({ open: false, id: null, parent: null, code: '', name: '', error: '' });
  const editDepth = $derived(editing.id ? depth(byId.get(editing.id)!) : editing.parent ? depth(byId.get(editing.parent)!) + 1 : 0);
  const editFrozen = $derived(!!editing.id && frozen.has(editing.id));
  const editInfo = $derived(editing.id ? tree?.info[editing.id] : undefined);
  function openAdd(parent: string | null) {
    editing = { open: true, id: null, parent, code: '', name: '', error: '' };
  }
  function openEdit(c: Category) {
    editing = { open: true, id: c.id, parent: c.parent_id, code: c.code, name: c.name, error: '' };
  }
  async function submitEdit(e: SubmitEvent) {
    e.preventDefault();
    const { id: cid, parent, code, name } = editing;
    const next = cid
      ? cats.map((c) => (c.id === cid ? { ...c, code: editFrozen ? c.code : code, name } : c))
      : [...cats, { id: crypto.randomUUID(), parent_id: parent, code, name }];
    const err = await saveCats(next);
    if (err) {
      editing.error = err;
      return;
    }
    editing.open = false;
    if (parent && !openIds.has(parent)) toggle(parent);
    feedback.toast(cid ? 'Category saved' : `${name.trim()} added`);
  }

  // Parameter templates (PART-06) in their own dialog.
  let paramEdit = $state<{ open: boolean; id: string; params: { name: string; unit: string | null; required: boolean }[]; error: string }>({ open: false, id: '', params: [], error: '' });
  function openParams(c: Category) {
    paramEdit = { open: true, id: c.id, params: (c.params ?? []).map((t) => ({ name: t.name, unit: t.unit ?? null, required: !!t.required })), error: '' };
  }
  async function submitParams(e: SubmitEvent) {
    e.preventDefault();
    const err = await saveCats(cats.map((c) => (c.id === paramEdit.id ? { ...c, params: paramEdit.params } : c)));
    if (err) {
      paramEdit.error = err;
      return;
    }
    paramEdit.open = false;
    feedback.toast('Parameters saved');
  }

  async function remove(c: Category) {
    const ids = new Set([c.id]);
    let grew = true;
    while (grew) {
      grew = false;
      for (const x of cats) if (x.parent_id && ids.has(x.parent_id) && !ids.has(x.id)) ids.add(x.id), (grew = true);
    }
    const ok = await confirmAction({
      title: `Remove ${c.name}?`,
      message: ids.size > 1 ? `Its ${ids.size - 1} sub-categor${ids.size === 2 ? 'y goes' : 'ies go'} too. No parts are filed in any of them.` : 'No parts are filed in it.',
      confirmLabel: 'Remove',
    });
    if (!ok) return;
    const err = await saveCats(cats.filter((x) => !ids.has(x.id)));
    feedback.toast(err || `${c.name} removed`, err ? 'error' : undefined);
  }

  async function saveWidths(e: SubmitEvent) {
    e.preventDefault();
    const w = widths.split(/[,\s]+/).filter(Boolean).map(Number);
    const err = await saveCats(cats, w);
    feedback.toast(err || 'Code lengths saved', err ? 'error' : undefined);
  }

  let scheme = $state({ designed_letter: '', catalogue_letter: '', raw_letter: 'R', mix_letter: 'M', number_width: 5 });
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
  {#each kids(parent) as c (c.id)}
    {@const sub = kids(c.id)}
    {@const n = total(c.id)}
    {@const isOpen = openIds.has(c.id)}
    <li class="cat-row">
      <div class="cat-line">
        {#if sub.length}
          <button class="cat-toggle" aria-expanded={isOpen} aria-label={`${isOpen ? 'Hide' : 'Show'} sub-categories of ${c.name}`} onclick={() => toggle(c.id)}>
            <Icon name="chevron" size={16} />
          </button>
        {:else}
          <span class="cat-toggle" aria-hidden="true"></span>
        {/if}
        <span class="cat-code mono" title={frozen.has(c.id) ? `Part numbers use this code (${prefix(c.id)}), so it can’t change` : `Code ${prefix(c.id)}`}>
          {c.code}{#if frozen.has(c.id) && editable}<span class="cat-lock" aria-label="fixed">🔒</span>{/if}
        </span>
        <span class="cat-name">
          {c.name}
          {#if sub.length && !isOpen}<span class="small muted cat-sub"> · {sub.length} sub-categor{sub.length === 1 ? 'y' : 'ies'}</span>{/if}
          {#if c.params?.length}<span class="small muted"> · asks for {c.params.map((p) => (p.unit ? `${p.name} (${p.unit})` : p.name) + (p.required ? ' (required)' : '')).join(', ')}</span>{/if}
        </span>
        {#if n}<a class="small cat-count" href={`/w/${id}/parts?category=${c.id}`} onclick={navigate}>{n} part{n === 1 ? '' : 's'}</a>{/if}
        {#if editable}
          <Menu
            label={`Actions for ${c.name}`}
            items={[
              { label: frozen.has(c.id) ? 'Rename…' : 'Edit code and name…', onselect: () => openEdit(c) },
              { label: 'Add sub-category…', onselect: () => openAdd(c.id), hidden: depth(c) + 1 >= levelWidths.length || !!tree?.used[c.id] },
              { label: c.params?.length ? `Parameters (${c.params.length})…` : 'Parameters…', onselect: () => openParams(c) },
              { label: 'Remove…', onselect: () => remove(c), hidden: n > 0 },
            ]}
          />
        {/if}
      </div>
      {#if sub.length && isOpen}<ul class="cat-tree">{@render branch(c.id)}</ul>{/if}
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

    {#if cats.length === 0}
      <p class="card empty muted">{editable ? 'No categories yet. Add a top-level one to start, e.g. L for Launch vehicle.' : 'No categories.'}</p>
    {:else}
      <div class="row wrap cat-tools">
        <span class="small muted grow">{cats.length} categor{cats.length === 1 ? 'y' : 'ies'}{editable && frozen.size ? ' · 🔒 codes part numbers already use can’t change' : ''}</span>
        {#if allParents.length}<button class="button small" onclick={() => (openIds = allOpen ? new Set() : new Set(allParents))}>{allOpen ? 'Collapse all' : 'Expand all'}</button>{/if}
      </div>
      <ul class="cat-tree card">{@render branch(null)}</ul>
    {/if}
    {#if editable}
      <div class="row wrap">
        <button class="button" onclick={() => openAdd(null)}>Add top-level category</button>
      </div>
      <form class="row wrap" onsubmit={saveWidths}>
        <label class="small">Code length per level <input class="mono short" bind:value={widths} aria-describedby="widths-help" /></label>
        <span id="widths-help" class="small muted grow">
          e.g. “1, 2, 2”: one character for the top level, two for each level below.
          {#if fixedLevels}{fixedLevels === 1 ? 'The first level is' : `The first ${fixedLevels} levels are`} fixed: part numbers this year use {fixedLevels === 1 ? 'it' : 'them'}. Levels below can change, or add one.{/if}
        </span>
        <button class="button small" disabled={busy || widths === levelWidths.join(', ')}>Save</button>
      </form>
    {/if}

    <Dialog bind:open={editing.open} title={editing.id ? (editFrozen ? 'Rename category' : 'Edit category') : editing.parent ? `Add a sub-category to ${byId.get(editing.parent)?.name ?? ''}` : 'Add a top-level category'}>
      <form class="stack" onsubmit={submitEdit}>
        <label>
          Code
          <input class="mono short" bind:value={editing.code} maxlength={levelWidths[editDepth] ?? 3} required disabled={editFrozen} aria-describedby="code-help" style="text-transform: uppercase" />
          <span id="code-help" class="small muted">
            {#if editFrozen}Part numbers already use it ({prefix(editing.id!)}), so it can’t change. The name can.{:else}{levelWidths[editDepth] ?? '?'} character{levelWidths[editDepth] === 1 ? '' : 's'}, letters or digits; part numbers include it.{/if}
          </span>
        </label>
        <label>Name <input bind:value={editing.name} maxlength="100" required /></label>
        {#if editInfo?.next_designed}
          <p class="small muted">Next numbers here: <span class="mono">{editInfo.next_designed} · {editInfo.next_catalogue}</span></p>
        {/if}
        {#if editing.error}<p class="field-error" role="alert">{editing.error}</p>{/if}
        <div class="row dialog-actions">
          <button type="button" class="button" onclick={() => (editing.open = false)}>Cancel</button>
          <button class="button primary" disabled={busy}>{editing.id ? 'Save' : 'Add'}</button>
        </div>
      </form>
    </Dialog>

    <Dialog bind:open={paramEdit.open} title={`Parameters: ${byId.get(paramEdit.id)?.name ?? ''}`}>
      <form class="stack" onsubmit={submitParams}>
        <p class="small muted">Parts created in {byId.get(paramEdit.id)?.name ?? 'this category'} or below are asked for these. A <strong>required</strong> one must be filled in to create a part, and can’t be cleared later. Changing them doesn’t touch existing parts: one missing a newly required value shows it as missing.</p>
        {#each paramEdit.params as t, i (i)}
          <div class="row">
            <input class="grow" aria-label={`Parameter ${i + 1} name`} placeholder="Name, e.g. Voltage" bind:value={t.name} maxlength="100" />
            <input class="short" aria-label={`Parameter ${i + 1} unit`} placeholder="Unit" bind:value={t.unit} maxlength="20" />
            <label class="check-inline small"><input type="checkbox" aria-label={`Parameter ${i + 1} required`} bind:checked={t.required} /> Required</label>
            <button type="button" class="button icon" aria-label={`Remove parameter ${t.name || i + 1}`} onclick={() => (paramEdit.params = paramEdit.params.filter((_, j) => j !== i))}>×</button>
          </div>
        {/each}
        <div><button type="button" class="button small" disabled={paramEdit.params.length >= 50} onclick={() => (paramEdit.params = [...paramEdit.params, { name: '', unit: '', required: false }])}>Add parameter</button></div>
        {#if paramEdit.error}<p class="field-error" role="alert">{paramEdit.error}</p>{/if}
        <div class="row dialog-actions">
          <button type="button" class="button" onclick={() => (paramEdit.open = false)}>Cancel</button>
          <button class="button primary" disabled={busy}>Save parameters</button>
        </div>
      </form>
    </Dialog>

    <h2>How to read our part numbers</h2>
    <IpnDecoder scheme={settings.scheme} tree={tree.tree} workspaceName={ws.personal ? 'Personal' : ws.name} />

    {#if isAdmin}
      <h2>Part number format</h2>
      <form class="card stack" onsubmit={saveScheme}>
        <div class="row wrap">
          <label>Designed letter <input class="mono short" bind:value={scheme.designed_letter} maxlength="1" disabled={settings.parts > 0} /></label>
          <label>Catalogue letter <input class="mono short" bind:value={scheme.catalogue_letter} maxlength="1" disabled={settings.parts > 0} /></label>
          <label>Raw material letter <input class="mono short" bind:value={scheme.raw_letter} maxlength="1" disabled={!!settings.raw_parts} /></label>
          <label>Mixture letter <input class="mono short" bind:value={scheme.mix_letter} maxlength="1" disabled={!!settings.mix_parts} /></label>
          <label>Number digits <input class="short" type="number" min="4" max="6" bind:value={scheme.number_width} disabled={settings.parts > 0} /></label>
        </div>
        {#if settings.parts > 0}<p class="small muted">Fixed once the first part exists{[!settings.raw_parts && 'the raw material letter until the first raw part', !settings.mix_parts && 'the mixture letter until the first recipe'].filter(Boolean).map((s, i) => `${i ? ' and ' : ', except '}${s}`).join('')}.</p>{/if}
        {#if !settings.parts || !settings.raw_parts || !settings.mix_parts}<div class="row"><button class="button">Save format</button></div>{/if}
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
