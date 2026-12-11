<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { connection } from '../connection.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import { inventory, itemName, type ItemView } from './api';
  import { useReason } from './remember';

  // Count a bin or shelf in one go (docs/ui-flows/stock/count-stock.md): every lot and bulk item
  // there, a field each (blank = not counted), one reason. Saving posts one correction (STK-05
  // adjust) per changed item; the server still refuses anything wrong, item by item.
  let { open = $bindable(false), workspaceId, where, items, ondone }: { open: boolean; workspaceId: string; where: string; items: ItemView[]; ondone: () => void } = $props();

  const countable = $derived(items.filter((v) => v.item.tracking !== 'serial' && (v.item.status === 'ok' || v.item.status === 'damaged')));
  const serials = $derived(items.length - countable.length);
  let counts = $state<Record<string, string>>({});
  let reason = $state('Cycle count');
  let busy = $state(false);
  let errors = $state<Record<string, string>>({});

  $effect(() => {
    if (open)
      untrack(() => {
        counts = {};
        errors = {};
        reason = 'Cycle count';
      });
  });

  const entered = $derived(countable.filter((v) => (counts[v.item.id] ?? '').trim() !== ''));
  const changed = $derived(entered.filter((v) => Number(counts[v.item.id]) !== Number(v.item.qty)));

  async function save(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    errors = {};
    const api = inventory(workspaceId);
    let done = 0;
    for (const v of changed) {
      try {
        await api.stockOp(v.item.id, 'adjust', { qty: counts[v.item.id]!.trim(), reason: reason.trim() });
        done++;
      } catch (err) {
        errors[v.item.id] = err instanceof Error ? err.message : String(err);
      }
    }
    busy = false;
    useReason(workspaceId, reason);
    const matched = entered.length - changed.length;
    if (Object.keys(errors).length === 0) {
      open = false;
      feedback.toast(`${done} changed, ${matched} matched`);
    }
    ondone();
  }
</script>

<Dialog bind:open title={`Count ${where}`}>
  <form class="stack" onsubmit={save}>
    {#if countable.length}
      <p class="small muted">Type what’s actually there. Leave a box empty to skip it.</p>
      <ul class="list card count-list">
        {#each countable as v (v.item.id)}
          <li class="row wrap">
            <label class="grow row">
              <span class="grow">{itemName(v)} <span class="small muted mono">{v.ipn}</span><br /><span class="small muted">Record: {v.item.qty}{v.unit && v.unit !== 'ea' ? ` ${v.unit}` : ''}</span></span>
              <input class="short" inputmode="decimal" bind:value={counts[v.item.id]} aria-label={`Counted ${itemName(v)}`} />
            </label>
            {#if errors[v.item.id]}<p class="field-error" role="alert">{errors[v.item.id]}</p>{/if}
          </li>
        {/each}
      </ul>
      {#if serials}<p class="small muted">{serials} serial-numbered item{serials === 1 ? ' isn’t' : 's aren’t'} listed: each is one unit, so check them by scanning.</p>{/if}
      <label>Reason <input bind:value={reason} maxlength="2000" required /></label>
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button primary" disabled={!connection.online || busy || entered.length === 0}>
          {connection.online ? (changed.length ? `Save ${changed.length} change${changed.length === 1 ? '' : 's'}` : 'Save counts') : 'Needs a connection'}
        </button>
      </div>
    {:else}
      <p>Nothing here can be counted: there’s no lot or bulk stock{serials ? ', only serial-numbered items' : ''}.</p>
      <div class="row dialog-actions"><button type="button" class="button" onclick={() => (open = false)}>Close</button></div>
    {/if}
  </form>
</Dialog>
