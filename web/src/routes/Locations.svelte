<script lang="ts">
  import CountLocationDialog from '../lib/inventory/CountLocationDialog.svelte';
  import { onDestroy } from 'svelte';
  import { isNoAccess, workspaces, type Member, type WorkspaceDetail } from '../lib/api';
  import Dialog from '../lib/components/Dialog.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import LabelDialog from '../lib/labels/LabelDialog.svelte';
  import { inventory, locationChildren, locationOptions, STATUS_LABEL, STOCK_SORTS, type HistView, type ItemView, type Location } from '../lib/inventory/api';
  import InvNav from '../lib/inventory/InvNav.svelte';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import StockHistory from '../lib/inventory/StockHistory.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { setParam } from '../lib/urlstate';
  import { feedback } from '../lib/ui/feedback.svelte';

  // STK-01: the location tree. Pick a location to see what's in it (and below it), add
  // sub-locations, rename, move or retire it, and see its history (STK-12).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let all = $state<{ location: Location; items: number }[] | null>(null);
  let members = $state<Member[]>([]);
  let view = $state<{ location: Location; path: string[]; children: Location[]; items: ItemView[] } | null>(null);
  let history = $state<HistView[] | null>(null);
  let error = $state('');
  let noAccess = $state(false);
  let adding = $state(false);
  let renaming = $state(false);
  let moving = $state(false);
  let name = $state('');
  let target = $state('');
  let formError = $state('');

  // svelte-ignore state_referenced_locally
  const live = new InventoryLive(id);
  // svelte-ignore state_referenced_locally
  const api = inventory(id);
  onDestroy(() => live.close());

  const selected = $derived(router.param('at') ?? 'root');
  const deep = $derived(router.param('deep') === '1');
  // INV-06: by part name; with the places inside included, by place first.
  const defaultSort = $derived(deep ? 'location' : 'part');
  const sort = $derived(router.param('sort') ?? '');
  const locations = $derived(all?.map((l) => l.location) ?? []);
  const counts = $derived(new Map(all?.map((l) => [l.location.id, l.items]) ?? []));
  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));

  async function loadAll() {
    try {
      const [w, l] = await Promise.all([workspaces.get(id), api.locations()]);
      ws = w;
      all = l.locations;
      workspaces.members(id).then((m) => (members = m)).catch(() => {});
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  async function loadView() {
    try {
      view = await api.location(selected, deep, sort);
      history = null;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  loadAll();
  $effect(() => {
    void [selected, deep, sort];
    loadView();
  });
  const off = live.on({
    locations: () => (loadAll(), loadView()),
    stock: () => (loadAll(), loadView()),
  });
  onDestroy(off);

  async function act(fn: () => Promise<unknown>, msg: string) {
    formError = '';
    try {
      await fn();
      adding = renaming = moving = false;
      feedback.toast(msg);
      await Promise.all([loadAll(), loadView()]);
    } catch (e) {
      formError = e instanceof Error ? e.message : String(e);
    }
  }
  async function retire(off: boolean) {
    try {
      await api.updateLocation(selected, { inactive: off });
      feedback.toast(off ? 'Location retired' : 'Location restored');
      await Promise.all([loadAll(), loadView()]);
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }
  async function showHistory() {
    history = await api.locationHistory(selected).catch(() => []);
  }
  let labelOpen = $state(false);
  let counting = $state(false);
</script>

{#snippet branch(parent: string | null, depth: number)}
  {#each locationChildren(locations, parent) as l (l.id)}
    <li>
      <a href={`/w/${id}/locations?at=${l.id}`} onclick={navigate} aria-current={l.id === selected ? 'page' : undefined} class:inactive={l.inactive}>
        {l.name}{#if counts.get(l.id)}<span class="small muted">&nbsp;· {counts.get(l.id)}</span>{/if}{#if l.inactive}<span class="small muted">&nbsp;(retired)</span>{/if}
      </a>
      {#if depth < 17 && locationChildren(locations, l.id).length}<ul>{@render branch(l.id, depth + 1)}</ul>{/if}
    </li>
  {/each}
{/snippet}

{#if noAccess}
  <section class="stack"><PageHeader title="No access" /><p>You’re not a member of this workspace, or it doesn’t exist.</p></section>
{:else if !all}
  <section class="stack"><LoadState {error} onretry={loadAll} /></section>
{:else}
  <section class="stack">
    <PageHeader title="Locations">
      {#snippet crumbs()}
        <nav class="crumbs small" aria-label="Location">
          <a href={`/w/${id}/stock`} onclick={navigate}>Stock</a>
        </nav>
      {/snippet}
    </PageHeader>
    <InvNav workspaceId={id} current="locations" />

    <div class="locations-layout">
      <nav class="card location-tree" aria-label="Location tree"><ul>{@render branch(null, 0)}</ul></nav>

      {#if view}
        <div class="stack">
          <div class="row wrap">
            <h2 class="grow">{view.path.join(' › ')}{#if view.location.inactive}<span class="tag tag-muted">Retired</span>{/if}</h2>
            <button class="button small" onclick={() => (labelOpen = true)}>Label</button>
            {#if canEdit && view.items.length}<button class="button small" onclick={() => (counting = true)}>Count this location</button>{/if}
            {#if canEdit && !view.location.inactive}
              <button class="button small primary" onclick={() => ((name = ''), (formError = ''), (adding = true))}>Add location in {view.location.name}</button>
              <button class="button small" onclick={() => ((name = view!.location.name), (formError = ''), (renaming = true))}>Rename</button>
              {#if view.location.parent_id}
                <button class="button small" onclick={() => ((target = ''), (formError = ''), (moving = true))}>Move</button>
                <button class="button small" onclick={() => retire(true)}>Retire</button>
              {/if}
            {:else if canEdit && view.location.inactive}
              <button class="button small" onclick={() => retire(false)}>Restore</button>
            {/if}
          </div>
          <div class="row wrap">
            <label class="chip-toggle"><input type="checkbox" checked={deep} onchange={(e) => setParam('deep', (e.currentTarget as HTMLInputElement).checked ? '1' : null)} /> Include locations inside</label>
            {#if view.items.length > 1}
              <select class="sort-select" aria-label="Sort stock here" value={sort || defaultSort} onchange={(e) => { const v = (e.currentTarget as HTMLSelectElement).value; setParam('sort', v === defaultSort ? null : v); }}>
                {#each STOCK_SORTS as s (s.value)}<option value={s.value}>{s.label}</option>{/each}
              </select>
            {/if}
          </div>
          {#if view.items.length}
            <ul class="items card" aria-label="Stock here">
              {#each view.items as v (v.item.id)}
                <li>
                  <a class="item" href={`/w/${id}/stock/${v.item.id}`} onclick={navigate}>
                    <span class="item-text">
                      <span class="item-title-line">
                        <span class="item-name">{v.part?.name ?? 'Part'}</span>
                        {#if v.item.serial || v.item.lot}<span class="mono">{v.item.serial ?? v.item.lot}</span>{/if}
                        {#if v.item.status !== 'ok'}<span class="tag tag-warn">{STATUS_LABEL[v.item.status]}</span>{/if}
                      </span>
                      <span class="item-meta"><span class="mono">{v.ipn}</span>{' · '}{v.item.qty}{v.unit && v.unit !== 'ea' ? ` ${v.unit}` : ''}{#if deep && v.location}{' · '}{v.location.slice(view.path.length).join(' › ') || 'here'}{/if}</span>
                    </span>
                  </a>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="muted small">Nothing stored here{deep ? ' or inside' : ''}.</p>
          {/if}
          {#if view.location.notes}<p class="small">{view.location.notes}</p>{/if}
          {#if history === null}
            <p><button class="button small" onclick={showHistory}>History</button></p>
          {:else}
            <h3>History</h3>
            <StockHistory workspaceId={id} rows={history} {members} filename={`${view.location.name}-history.csv`} />
          {/if}
        </div>
      {/if}
    </div>
  </section>

  {#if view}<CountLocationDialog bind:open={counting} workspaceId={id} where={view.path.at(-1) ?? 'here'} items={view.items} ondone={loadView} />{/if}

  <Dialog bind:open={adding} title="Add location">
    <form class="stack" onsubmit={(e) => (e.preventDefault(), act(() => api.addLocation(name.trim(), selected), 'Location added'))}>
      <label>Name <input bind:value={name} maxlength="100" required /></label>
      <p class="small muted">Inside {view?.path.join(' › ')}</p>
      {#if formError}<p class="error" role="alert">{formError}</p>{/if}
      <div class="row dialog-actions"><button type="button" class="button" onclick={() => (adding = false)}>Cancel</button><button class="button primary">Add</button></div>
    </form>
  </Dialog>
  <Dialog bind:open={renaming} title="Rename location">
    <form class="stack" onsubmit={(e) => (e.preventDefault(), act(() => api.updateLocation(selected, { name: name.trim() }), 'Renamed'))}>
      <label>Name <input bind:value={name} maxlength="100" required /></label>
      {#if formError}<p class="error" role="alert">{formError}</p>{/if}
      <div class="row dialog-actions"><button type="button" class="button" onclick={() => (renaming = false)}>Cancel</button><button class="button primary">Rename</button></div>
    </form>
  </Dialog>
  <Dialog bind:open={moving} title="Move location">
    <form class="stack" onsubmit={(e) => (e.preventDefault(), act(() => api.updateLocation(selected, { parent_id: target }), 'Moved'))}>
      <label>
        Put it inside
        <select bind:value={target} required>
          <option value="" disabled>Choose…</option>
          {#each locationOptions(locations).filter((o) => o.id !== selected && o.id !== view?.location.parent_id) as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
        </select>
      </label>
      <p class="small muted">Everything stored in it moves along. A location can’t go inside itself.</p>
      {#if formError}<p class="error" role="alert">{formError}</p>{/if}
      <div class="row dialog-actions"><button type="button" class="button" onclick={() => (moving = false)}>Cancel</button><button class="button primary" disabled={!target}>Move</button></div>
    </form>
  </Dialog>
{/if}

{#if view}
  <LabelDialog
    bind:open={labelOpen}
    workspaceId={id}
    title={`Label: ${view.location.name}`}
    records={[{ kind: 'location', id: view.location.id, ipn: '', revision: null, name: view.location.name, extra: view.path.length > 1 ? view.path.slice(0, -1).join(' › ') : null }]}
  />
{/if}
