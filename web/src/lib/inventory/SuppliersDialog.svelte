<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import { FORMS, type Part, type SupplierListing } from './api';

  // PART-09/10: where to buy a part. A pack can be in any unit the part's form accepts (a 200 g
  // pot of resin, a 50 m roll, a bag of 100); prices are USD per pack at a quantity of packs.
  // The server checks everything again (SEC-04).
  let { open = $bindable(false), part, form, onsave }: { open: boolean; part: Part; form: string; onsave: (list: SupplierListing[]) => Promise<void> } = $props();

  type Row = Omit<SupplierListing, 'moq' | 'lead_days'> & { moq: string; lead_days: string };
  let rows = $state<Row[]>([]);
  let error = $state('');
  let busy = $state(false);

  const UNITS: Record<string, string> = {
    count: 'ea (or g, kg, oz, lb once the unit mass is set)',
    length: 'mm, cm, m, in, ft, yd (or a mass once the linear density is set)',
    area: 'mm², cm², m², in², ft², yd² (or a mass with the areal density)',
    liquid: 'g, kg, oz, lb, or mL, L, fl oz, qt, gal once the density is set',
    filament: 'spools, g, kg, oz, lb, or m, ft once the grams per meter is set',
  };
  const defaultUnit = $derived(FORMS.find((f) => f.value === form)?.unit ?? 'ea');

  $effect(() => {
    if (open) {
      rows = part.suppliers.map((s) => ({ ...s, price_breaks: s.price_breaks.map((b) => ({ ...b })), moq: s.moq ?? '', lead_days: s.lead_days ?? '' }));
      error = '';
    }
  });

  function add() {
    rows.push({
      id: crypto.randomUUID(),
      supplier: '',
      sku: '',
      url: '',
      pack_amount: '1',
      pack_unit: defaultUnit,
      price_breaks: [{ qty: '1', usd: '' }],
      currency: 'USD',
      moq: '',
      lead_days: '',
      revision_id: null,
      preferred: rows.length === 0,
    });
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = '';
    try {
      await onsave(
        rows.map((r) => ({
          ...r,
          supplier: r.supplier.trim(),
          sku: r.sku.trim(),
          url: r.url.trim(),
          price_breaks: r.price_breaks.filter((b) => b.qty.trim() && b.usd.trim()),
          moq: r.moq.trim() || null,
          lead_days: r.lead_days.trim() || null,
        })),
      );
      open = false;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Suppliers">
  <form class="stack" onsubmit={submit}>
    {#each rows as r, i (r.id)}
      <fieldset class="card stack-tight supplier-edit">
        <legend class="sr-only">Listing {i + 1}</legend>
        <div class="row wrap">
          <label class="grow">Supplier <input bind:value={r.supplier} maxlength="200" required /></label>
          <label class="grow">SKU <input bind:value={r.sku} maxlength="200" /></label>
        </div>
        <label>Link <input type="url" bind:value={r.url} maxlength="2000" placeholder="https://" /></label>
        <div class="row wrap">
          <label>Pack size <input class="short" bind:value={r.pack_amount} inputmode="decimal" required /></label>
          <label>Unit <input class="short" bind:value={r.pack_unit} maxlength="10" /></label>
          <label>Min. order (packs) <input class="short" bind:value={r.moq} inputmode="decimal" /></label>
          <label>Lead time (days) <input class="short" bind:value={r.lead_days} inputmode="decimal" /></label>
        </div>
        <span class="small muted">Units: {UNITS[form] ?? ''}</span>
        <div class="stack-tight">
          <span class="small">Price per pack (USD)</span>
          {#each r.price_breaks as b, j (j)}
            <div class="row">
              <label class="row small">from <input class="short" aria-label="Packs" bind:value={b.qty} inputmode="decimal" /> packs</label>
              <label class="row small">$ <input class="short" aria-label="Price per pack" bind:value={b.usd} inputmode="decimal" /></label>
              <button type="button" class="button icon" aria-label="Remove price break" onclick={() => r.price_breaks.splice(j, 1)}>×</button>
            </div>
          {/each}
          <div><button type="button" class="button small" onclick={() => r.price_breaks.push({ qty: '', usd: '' })}>Add price break</button></div>
        </div>
        <div class="row wrap">
          <label class="row"><input type="radio" name="preferred" checked={r.preferred} onchange={() => rows.forEach((x, k) => (x.preferred = k === i))} /> Preferred</label>
          {#if part.kind === 'designed'}
            <label class="row small">
              For
              <select bind:value={r.revision_id}>
                <option value={null}>any revision</option>
                {#each part.revisions as rev (rev.id)}<option value={rev.id}>Rev {rev.letter}</option>{/each}
              </select>
            </label>
          {/if}
          <span class="grow"></span>
          <button type="button" class="button danger" onclick={() => rows.splice(i, 1)}>Remove listing</button>
        </div>
      </fieldset>
    {/each}
    <div><button type="button" class="button" onclick={add}>Add a supplier</button></div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy}>Save suppliers</button>
    </div>
  </form>
</Dialog>
