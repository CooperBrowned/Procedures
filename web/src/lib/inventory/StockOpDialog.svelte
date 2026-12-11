<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { connection } from '../connection.svelte';
  import { inventory, itemName, type ItemView, type Location, type StockItem, type StockOpName } from './api';
  import LocationSelect from './LocationSelect.svelte';
  import PartPicker from './PartPicker.svelte';

  // STK-05: one operation on one stock item. The server checks everything again and refuses
  // anything that would go below zero (STK-06), with the shortfall.
  let {
    op = $bindable(null),
    workspaceId,
    view,
    locations,
    ondone,
  }: { op: StockOpName | 'scrap' | 'damaged' | 'ok' | null; workspaceId: string; view: ItemView; locations: Location[]; ondone: (items: StockItem[]) => void } = $props();

  let open = $state(false);
  let qty = $state('');
  let unit = $state('');
  let to = $state('');
  let reason = $state('');
  let parent = $state<{ id: string; label: string } | null>(null);
  let parents = $state<ItemView[]>([]);
  let error = $state('');
  let busy = $state(false);

  const it = $derived(view.item);
  const serial = $derived(it.tracking === 'serial');
  const u = $derived(view.unit ?? 'ea');
  const TITLES = { move: 'Move', adjust: 'Correct the count', split: 'Split', 'use-up': 'Use up', install: 'Install', uninstall: 'Remove (uninstall)', status: 'Change status', scrap: 'Scrap', damaged: 'Mark damaged', ok: 'Mark OK' } as const;

  $effect(() => {
    const o = op;
    untrack(() => {
      open = o !== null;
      if (o) {
        qty = o === 'adjust' ? it.qty : '';
        unit = to = reason = error = '';
        parent = null;
        parents = [];
      }
    });
  });
  $effect(() => {
    if (!open) op = null;
  });

  // Install: serial items of any part, found by the part picker then listed.
  async function pickParentPart(partId: string) {
    const all = await inventory(workspaceId).stock({ part: partId });
    parents = all.filter((v) => v.item.tracking === 'serial' && v.item.id !== it.id && (v.item.status === 'ok' || v.item.status === 'installed'));
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!op) return;
    busy = true;
    error = '';
    const api = inventory(workspaceId);
    try {
      const q = qty.trim() ? { qty: qty.trim(), unit: unit.trim() } : {};
      const r = reason.trim() || undefined;
      let res: { items: StockItem[] } = { items: [] };
      switch (op) {
        case 'move':
          res = await api.stockOp(it.id, 'move', { ...q, to_location_id: to });
          break;
        case 'adjust':
        case 'split':
          res = await api.stockOp(it.id, op, { ...q, reason: r });
          break;
        case 'use-up':
          res = await api.stockOp(it.id, 'use-up', { ...(serial ? {} : q), reason: r });
          break;
        case 'install':
          res = await api.stockOp(it.id, 'install', { parent_id: parent?.id });
          break;
        case 'uninstall':
          res = await api.stockOp(it.id, 'uninstall', { to_location_id: to });
          break;
        case 'scrap':
          res = await api.stockOp(it.id, 'status', { status: 'scrapped', reason: r });
          break;
        case 'damaged':
        case 'ok':
          res = await api.stockOp(it.id, 'status', { status: op, reason: r });
          break;
      }
      open = false;
      ondone(res.items);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={op ? `${TITLES[op]}: ${itemName(view)}` : ''}>
  {#if op}
    <form class="stack" onsubmit={submit}>
      {#if (op === 'move' || op === 'split' || op === 'use-up' || op === 'adjust') && !serial}
        <div class="row">
          <label class="grow">
            {op === 'adjust' ? 'Counted quantity' : op === 'move' ? 'How much (blank: all of it)' : op === 'split' ? 'How much to split off' : 'How much was used'}
            <input bind:value={qty} inputmode="decimal" required={op !== 'move'} />
          </label>
          <!-- Counted parts can be entered by weight (g) when the part has a unit mass; the server converts. -->
          {#if u !== 'ea' || view.part?.form === 'count'}<label>Unit <input class="short" bind:value={unit} placeholder={u} title={u === 'ea' ? 'ea, or g to enter it by weight (needs the part’s unit mass)' : undefined} /></label>{/if}
        </div>
        <p class="small muted">There’s {it.qty} {u} in this item.</p>
      {/if}
      {#if op === 'move' || op === 'uninstall'}
        <LocationSelect {locations} bind:value={to} label={op === 'move' ? 'Move to' : 'Put it in'} exclude={op === 'move' && it.location_id ? [it.location_id] : []} />
      {/if}
      {#if op === 'install'}
        {#if parent}
          <p>Install into <strong>{parent.label}</strong> <button type="button" class="button small" onclick={() => (parent = null)}>Change</button></p>
        {:else}
          <PartPicker {workspaceId} label="What it goes into" onpick={(p) => pickParentPart(p.id)} />
          {#if parents.length}
            <ul class="list card">
              {#each parents as v (v.item.id)}
                <li><button type="button" class="picker-item" onclick={() => (parent = { id: v.item.id, label: itemName(v) })}>{itemName(v)} <span class="small muted">{v.location?.join(' › ') ?? 'installed'}</span></button></li>
              {/each}
            </ul>
          {/if}
        {/if}
        <p class="small muted">Installed items stay on record and can be removed later. Lot and untracked stock is used up instead.</p>
      {/if}
      {#if op === 'adjust' || op === 'use-up' || op === 'scrap' || op === 'damaged'}
        <label>Reason{op === 'damaged' ? ' (optional)' : ''} <input bind:value={reason} maxlength="2000" required={op !== 'damaged'} /></label>
      {/if}
      {#if op === 'use-up'}<p class="small muted">Used up means gone into something for good. To put it inside an assembly where it can come out again, use Install.</p>{/if}
      {#if op === 'scrap'}<p class="small muted">Scrapped stock is kept on record but leaves its location for good.</p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button primary" disabled={!connection.online || busy || ((op === 'move' || op === 'uninstall') && !to) || (op === 'install' && !parent)}>{connection.online ? TITLES[op] : 'Needs a connection'}</button>
      </div>
    </form>
  {/if}
</Dialog>
