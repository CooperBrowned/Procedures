<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import ScanPick from '../scan/ScanPick.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import AddStockDialog from './AddStockDialog.svelte';
  import { FORMS, inventory, type Location, type Part, type PartSummary } from './api';
  import PartPicker from './PartPicker.svelte';
  import { recentStockParts, type RecentPart } from './remember';

  // Add stock from the Stock tab (docs/ui-flows/stock/add-stock-that-arrived.md): which part
  // (search, scan its label, or one used recently), then the same form as on the part page.
  // "Add another part" comes back here with the location kept.
  let { open = $bindable(false), workspaceId, onadded }: { open: boolean; workspaceId: string; onadded: () => void } = $props();

  let recent = $state<RecentPart[]>([]);
  let scanning = $state(false);
  let searchText = $state('');
  let error = $state('');

  let part = $state<Part | null>(null);
  let next = $state<string | null>(null);
  let locations = $state<Location[]>([]);
  let adding = $state(false);
  const unit = $derived(FORMS.find((f) => f.value === part?.form)?.unit ?? 'ea');

  $effect(() => {
    if (!open) return;
    error = '';
    searchText = '';
    recent = recentStockParts(workspaceId);
  });

  async function choose(p: RecentPart) {
    error = '';
    try {
      const api = inventory(workspaceId);
      const [detail, stock, locs] = await Promise.all([api.part(p.id), api.partStock(p.id), api.locations()]);
      part = detail.part;
      next = stock.next ?? null;
      locations = locs.locations.map((l) => l.location);
      open = false;
      adding = true;
    } catch (e) {
      error = e instanceof Error ? e.message : 'Adding stock needs a connection.';
    }
  }
  const fromSummary = (p: PartSummary) => choose({ id: p.id, name: p.name, ipn: p.ipn });
</script>

<Dialog bind:open title="Add stock: which part?">
  <div class="stack">
    {#key searchText}
      <PartPicker {workspaceId} label="Search parts" initial={searchText} onpick={fromSummary} />
    {/key}
    <div class="row wrap">
      <button type="button" class="button" onclick={() => (scanning = true)}>Scan a part label</button>
    </div>
    {#if recent.length}
      <div class="stack-tight">
        <span class="small muted">Recent</span>
        <div class="pick-chips">
          {#each recent as r (r.id)}<button type="button" class="pick-chip" title={r.ipn} onclick={() => choose(r)}>{r.name}</button>{/each}
        </div>
      </div>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <p class="small muted">Lots of parts at once? Use Import from CSV on the Parts tab.</p>
  </div>
</Dialog>

<ScanPick
  bind:open={scanning}
  {workspaceId}
  kind="part"
  title="Scan a part label"
  onpick={async (id) => {
    try {
      const d = await inventory(workspaceId).part(id);
      choose({ id, name: d.part.name, ipn: d.summary.ipn });
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }}
  ontext={(text) => {
    // A manufacturer barcode: search for it.
    searchText = text;
  }}
/>

{#if part}
  <AddStockDialog
    bind:open={adding}
    {workspaceId}
    {part}
    {unit}
    {next}
    {locations}
    onadded={onadded}
    onanother={() => (open = true)}
  />
{/if}
