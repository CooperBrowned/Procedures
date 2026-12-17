<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import { inventory, itemName, resolveCode } from '../inventory/api';
  import { toast } from '../ui/feedback.svelte';
  import { codeFrom } from './code';
  import ScanView from './ScanView.svelte';

  // LBL-04 scan-to-move: scan the items, then the location they're going to.
  let { open = $bindable(false) }: { open: boolean } = $props();
  let items = $state<{ id: string; label: string }[]>([]);
  let workspace = $state<string | null>(null);
  let target = $state<{ id: string; label: string } | null>(null);
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (open) {
      items = [];
      workspace = null;
      target = null;
      error = '';
    }
  });

  async function scanned(text: string) {
    error = '';
    const code = codeFrom(text);
    if (!code) {
      error = 'That isn’t a label from this app.';
      return;
    }
    try {
      const r = await resolveCode(code);
      if (workspace && r.workspace_id !== workspace) {
        error = 'That’s in a different workspace from what you’ve scanned so far.';
        return;
      }
      const api = inventory(r.workspace_id);
      if (r.kind === 'item') {
        if (items.some((i) => i.id === r.id)) return;
        const d = await api.item(r.id);
        workspace = r.workspace_id;
        items = [...items, { id: r.id, label: itemName(d) }];
      } else if (r.kind === 'location') {
        const l = await api.location(r.id);
        workspace = r.workspace_id;
        target = { id: r.id, label: l.path.join(' › ') };
      } else if (r.kind === 'run') error = 'That label is for something a run hasn’t made yet.';
      else error = 'That’s a part label. Scan a stock item’s label, or a location’s.';
    } catch {
      error = 'That label isn’t in any of your workspaces.';
    }
  }

  async function move() {
    if (!workspace || !target || !items.length) return;
    busy = true;
    try {
      await inventory(workspace).moveMany(
        items.map((i) => i.id),
        target.id,
      );
      toast(`Moved ${items.length} item${items.length === 1 ? '' : 's'} to ${target.label}`);
      open = false;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Scan to move">
  {#if open}
    <div class="stack">
      <ScanView onscan={scanned} prompt={target ? 'Scan more items, or move them now.' : items.length ? 'Scan more items, then the location they’re going to.' : 'Scan the items to move, then the location.'} />
      {#if items.length}
        <ul class="list card">
          {#each items as i (i.id)}
            <li class="row"><span class="grow">{i.label}</span><button class="button icon" aria-label={`Don’t move ${i.label}`} onclick={() => (items = items.filter((x) => x.id !== i.id))}>✕</button></li>
          {/each}
        </ul>
      {/if}
      {#if target}<p>To <strong>{target.label}</strong></p>{/if}
      {#if error}<p class="field-error" role="alert">{error}</p>{/if}
      <button class="button primary" disabled={busy || !target || !items.length} onclick={move}>
        {items.length && target ? `Move ${items.length} item${items.length === 1 ? '' : 's'}` : 'Move'}
      </button>
    </div>
  {/if}
</Dialog>
