<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { connection } from '../connection.svelte';
  import LabelDialog from '../labels/LabelDialog.svelte';
  import { router } from '../router.svelte';
  import { inventory, locationOptions, pathOf, type Location, type Part, type StockItem, type YearTree } from './api';
  import PieceFiling from './PieceFiling.svelte';
  import LocationSelect from './LocationSelect.svelte';
  import { lastFiling, recentLocations, useFiling, useLocation, useStockPart } from './remember';
  import { labelDetail, labelExtra, pieceCode, sizeFrom, sizeText } from './raw';
  import SizeFields from './SizeFields.svelte';

  // STK-08: add stock — an amount in any unit the part takes, or packs of a supplier listing;
  // the total paid gives the unit price. Serial and lot numbers are assigned by the server
  // (STK-09) and shown before adding.
  let {
    open = $bindable(false),
    workspaceId,
    part,
    unit,
    next,
    locations,
    onadded,
    onanother,
  }: {
    open: boolean;
    workspaceId: string;
    part: Part;
    unit: string;
    next: string | null;
    locations: Location[];
    onadded: (n: number) => void;
    /** From the Stock tab: "Add another part", keeping the location. */
    onanother?: () => void;
  } = $props();

  // After adding: what happened, and the next things people do (add-stock-that-arrived.md §6).
  let added = $state<{ items: StockItem[]; where: string } | null>(null);
  let labelsOpen = $state(false);
  let recent = $state<string[]>([]);

  const locked = $derived(part.revisions.filter((r) => r.locked));
  let revision = $state('');
  let mode = $state<'amount' | 'packs'>('amount');
  let qty = $state('');
  let qtyUnit = $state('');
  let listing = $state('');
  let packs = $state('');
  let total = $state('');
  // STK-17: optional, e.g. "Fin stock".
  let itemName = $state('');
  let supplier = $state('');
  let supplierLot = $state('');
  let expiry = $state('');
  let location = $state('');
  let notes = $state('');
  let error = $state('');
  let busy = $state(false);
  // RAW-02: raw material comes as a number of pieces of one size.
  const shape = $derived(part.kind === 'raw' ? (part.shape ?? null) : null);
  // RAW-15: a liquid material has no shape, but its lots are filed like pieces.
  const material = $derived(part.kind === 'raw');
  let sizeMm = $state<Record<string, string | null>>({});
  // RAW-12: a material has no category, so its pieces are filed when added (its default if it
  // has one, RAW-13, else last time's on this device), and optionally reserved for that category.
  let tree = $state<YearTree | null>(null);
  let filedCat = $state('');
  let reserved = $state(false);
  let resets = $state(0);

  // Reset when the dialog opens (and only then: untrack keeps the fields from resetting each other).
  $effect(() => {
    if (open) untrack(reset);
  });
  function reset() {
    {
      revision = locked.at(-1)?.id ?? '';
      mode = 'amount';
      qty = packs = total = supplier = supplierLot = expiry = notes = error = '';
      qtyUnit = '';
      listing = part.suppliers.find((s) => s.preferred)?.id ?? part.suppliers[0]?.id ?? '';
      added = null;
      resets++;
      // The last location used on this device in this workspace, if it's still there.
      recent = recentLocations(workspaceId);
      const live = locationOptions(locations).map((o) => o.id);
      location = [location, ...recent].find((l) => l && live.includes(l)) ?? 'root';
      reserved = false;
      filedCat = '';
      if (material)
        inventory(workspaceId)
          .tree()
          .then((t) => {
            tree = t.tree;
            const pc = part.piece_category;
            const last = pc && pc.year === t.tree.year ? pc.category_id : lastFiling(workspaceId, part.id);
            filedCat = t.tree.categories.some((c) => c.id === last) ? last : '';
          })
          .catch(() => (tree = null));
    }
  }

  // IPN-01: `27CAS`, as the piece's code writes its filing.
  // IPN-01: where it's filed, for its label: a piece's own filing (RAW-12), else its part's category.
  const filedCodeOf = (it: StockItem) => {
    const f = it.filed ?? part.category;
    return f && tree && tree.year === f.year ? `${String(tree.year).padStart(2, '0')}${pathOf(tree, f.category_id).map((c) => c.code).join('')}` : null;
  };

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const size = shape ? sizeFrom(shape, sizeMm) : null;
    if (shape && !size) return void (error = 'Give every dimension of the pieces.');
    if (material && (!tree || !filedCat)) return void (error = shape ? 'Choose the category these pieces are filed under.' : 'Choose the category this stock is filed under.');
    busy = true;
    error = '';
    try {
      const r = await inventory(workspaceId).addStock({
        ...(size ? { size } : {}),
        ...(material && tree ? { filed: { year: tree.year, category_id: filedCat, reserved } } : {}),
        part_id: part.id,
        revision_id: part.kind === 'designed' ? revision : null,
        ...(mode === 'amount' ? { qty: qty.trim(), unit: qtyUnit.trim() } : { listing_id: listing, packs: packs.trim() }),
        total_paid: total.trim() || undefined,
        name: itemName.trim() || undefined,
        supplier: supplier.trim() || undefined,
        supplier_lot: supplierLot.trim() || undefined,
        expiry: expiry || undefined,
        location_id: location,
        notes: notes.trim() || undefined,
      });
      useLocation(workspaceId, location);
      if (material && filedCat) useFiling(workspaceId, part.id, filedCat);
      const rev = part.revisions.find((x) => x.id === revision);
      useStockPart(workspaceId, { id: part.id, name: part.name, ipn: rev?.ipn ?? part.filings.at(-1)?.ipn ?? '' });
      added = { items: r.items, where: locationOptions(locations).find((o) => o.id === location)?.label ?? '' };
      onadded(r.items.length);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={added ? 'Stock added' : `Add stock: ${part.name}`}>
  {#if added}
    {@const total = added.items.reduce((a, it) => a + Number(it.qty), 0)}
    {@const first = added.items[0]}
    <div class="stack">
      <p role="status">
        Added {shape ? `${total} piece${total === 1 ? '' : 's'}` : added.items.length > 1 ? `${added.items.length} items (${total}${unit === 'ea' ? '' : ` ${unit}`})` : `${first?.qty ?? ''}${unit === 'ea' ? '' : ` ${unit}`}`} of
        <strong>{part.name}</strong>{first?.size ? `, ${first.qty === '1' ? '' : 'each '}${sizeText(first.size)},` : ''}{added.where ? ` to ${added.where}` : ''}{first?.lot ? ` · lot ${first.lot}` : ''}{first?.serial ? ` · serial ${first.serial}${added.items.length > 1 ? ` to ${added.items.at(-1)?.serial}` : ''}` : ''}.
      </p>
      <div class="row wrap dialog-actions">
        <button class="button" onclick={() => (labelsOpen = true)}>Print label{added.items.length > 1 ? 's' : ''}</button>
        {#if added.items.length === 1}
          <button class="button" onclick={() => ((open = false), router.go(`/w/${workspaceId}/stock/${first!.id}`))}>Open item</button>
        {/if}
        {#if onanother}
          <button class="button primary" onclick={() => ((open = false), onanother())}>Add another part</button>
        {:else}
          <button class="button primary" onclick={() => (open = false)}>Done</button>
        {/if}
      </div>
    </div>
  {:else if part.kind === 'designed' && !locked.length}
    <p>Only locked revisions can be stocked. Lock Rev {part.revisions.at(-1)?.letter} first.</p>
    <div class="row dialog-actions"><button class="button" onclick={() => (open = false)}>Close</button></div>
  {:else}
    <form class="stack" onsubmit={submit}>
      {#if part.kind === 'designed'}
        <label>
          Revision
          <select bind:value={revision}>
            {#each locked as r (r.id)}<option value={r.id}>Rev {r.letter} ({r.ipn})</option>{/each}
          </select>
        </label>
      {/if}
      {#if shape}
        {#key resets}<SizeFields {shape} bind:values={sizeMm} legend="Size of each piece" />{/key}
      {/if}
      {#if material && tree}
        <PieceFiling {tree} bind:category={filedCat} bind:reserved />
      {/if}
      {#if part.suppliers.length && !shape}
        <div class="seg" role="group" aria-label="How much">
          <button type="button" class="seg-btn" aria-pressed={mode === 'amount'} onclick={() => (mode = 'amount')}>Amount</button>
          <button type="button" class="seg-btn" aria-pressed={mode === 'packs'} onclick={() => (mode = 'packs')}>Packs</button>
        </div>
      {/if}
      {#if shape}
        <label>Pieces <input class="short" bind:value={qty} inputmode="numeric" required placeholder="1" /></label>
      {:else if mode === 'amount'}
        <div class="row">
          <label class="grow">Quantity <input bind:value={qty} inputmode="decimal" required placeholder={part.tracking === 'serial' ? 'Number of units' : ''} /></label>
          <!-- Counted parts with a unit mass can be entered by weight in g (count-stock.md). -->
          {#if unit !== 'ea' || part.factors?.unit_mass}<label>Unit <input class="short" bind:value={qtyUnit} placeholder={unit} title={unit === 'ea' ? 'ea, or g to enter it by weight' : undefined} /></label>{/if}
        </div>
      {:else}
        <div class="row wrap">
          <label class="grow">
            Listing
            <select bind:value={listing}>
              {#each part.suppliers as s (s.id)}<option value={s.id}>{s.supplier}{s.sku ? ` ${s.sku}` : ''}: {s.pack_amount} {s.pack_unit} per pack</option>{/each}
            </select>
          </label>
          <label>Packs <input class="short" bind:value={packs} inputmode="decimal" required /></label>
        </div>
      {/if}
      {#if next}
        <p class="small muted">
          {#if part.tracking === 'serial'}Serial numbers start at <strong class="mono">{next}</strong>. They continue across revisions and never restart.{:else}This becomes lot <strong class="mono">{next}</strong>.{/if}
        </p>
      {/if}
      <label>Name <span class="small muted">(optional)</span> <input bind:value={itemName} maxlength="100" placeholder={shape ? 'e.g. Fin stock' : 'e.g. Spare set'} autocomplete="off" /></label>
      <label>Total paid (USD) <input bind:value={total} inputmode="decimal" placeholder={shape ? 'Optional: gives the price per piece' : 'Optional: gives the unit price'} /></label>
      <LocationSelect {locations} bind:value={location} {recent} {workspaceId} />
      <details>
        <summary>Supplier, lot and expiry</summary>
        <div class="stack-tight">
          <label>Supplier <input bind:value={supplier} maxlength="200" /></label>
          <label>Supplier’s lot or serial <input bind:value={supplierLot} maxlength="200" /></label>
          <label>Expires <input type="date" bind:value={expiry} /></label>
          <label>Notes <textarea bind:value={notes} maxlength="10000" rows="2"></textarea></label>
        </div>
      </details>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button class="button primary" disabled={!connection.online || busy || !location}>{connection.online ? 'Add stock' : 'Needs a connection'}</button>
      </div>
    </form>
  {/if}
</Dialog>

{#if added}
  {@const rev = part.revisions.find((r) => r.id === added!.items[0]?.revision_id)}
  <LabelDialog
    bind:open={labelsOpen}
    {workspaceId}
    title={added.items.length > 1 ? `Labels: ${part.name}` : `Label: ${part.name}`}
    records={added.items.map((it) => ({
      kind: 'item' as const,
      id: it.id,
      ipn: rev?.ipn ?? part.filings.at(-1)?.ipn ?? '',
      name: part.name,
      code: pieceCode(it), extra: labelExtra(it, filedCodeOf(it)),
      detail: labelDetail(it),
    }))}
  />
{/if}
