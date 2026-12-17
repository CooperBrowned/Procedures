<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import Icon from '../components/Icon.svelte';
  import { session } from '../session.svelte';
  import CategoryPicker from './CategoryPicker.svelte';
  import { router } from '../router.svelte';
  import { toast } from '../ui/feedback.svelte';
  import { inventory, paramTemplates, requiredForm, suggestTracking, TRACKING, type Form, type Kind, type Source, type Tracking, type TreeResponse } from './api';
  import { SHAPES, shapeInfo, type Shape } from './raw';

  const LIQUID_HELP = 'Resin, solvent, oil: measured by mass (grams), and by volume once the density is set. Each container is its own lot.';
  const FILAMENT_HELP = 'PLA, PETG, ABS, TPU: counted in spools and kept in grams, and by length once its grams per meter is set. Tracked by quantity only, unless it’s for flight-critical parts.';

  // PART-02..05, UNIT-01: a part needs a kind, a name, a leaf category, a unit form and tracking.
  // The IPN it will get is shown before it's created (IPN-11).
  let { open = $bindable(false), workspaceId, tree, category = '' }: { open: boolean; workspaceId: string; tree: TreeResponse; category?: string } = $props();

  // No default: the kind decides revisions and can't be changed later, so it's always a choice.
  // PART-03: a recipe is its own kind here (stored as a designed part numbered with R).
  let pick = $state<Kind | 'recipe' | null>(null);
  const kind = $derived<Kind | null>(pick === 'recipe' ? 'designed' : pick);
  const isMix = $derived(pick === 'recipe');
  let name = $state('');
  let categoryId = $state('');
  let tracking = $state<Tracking>('serial');
  let trackingTouched = $state(false);
  let source = $state<Source | ''>('');
  let manufacturer = $state('');
  let mpn = $state('');
  let expectedQty = $state('');
  let expires = $state(false);
  // Where to buy it, for catalog parts (optional; more on the part page).
  let supplier = $state('');
  let supplierUrl = $state('');
  let packAmount = $state('1');
  let price = $state('');
  let error = $state('');
  let busy = $state(false);
  // §30: raw material's shape, density (g/cm³, or g/m² for sheet) and price per kg.
  // RAW-15/17: or a liquid (resin, solvent) or 3D printer filament, which have no shape and are
  // measured by mass.
  let shape = $state<Shape | 'liquid' | 'filament' | null>(null);
  const liquid = $derived(shape === 'liquid');
  const filament = $derived(shape === 'filament');
  const bulk = $derived(liquid || filament);
  const pieceShape = $derived<Shape | null>(shape === 'liquid' || shape === 'filament' ? null : shape);
  // PART-02, RAW-15: each kind has one unit form.
  const form = $derived<Form>(kind ? requiredForm({ kind, is_mix: isMix, shape: pieceShape, form: filament ? 'filament' : null }) : 'count');
  // RAW-13: optionally, where its pieces are filed unless someone picks another.
  let pieceCat = $state('');
  let density = $state('');
  let perKg = $state('');
  // RAW-17: grams per spool (1 kg unless set), and whether it's for flight-critical parts: then
  // each spool is a lot. RAW-18: a container's empty weight, for liquids and those spools.
  let spoolG = $state('');
  let critical = $state(false);
  let tare = $state('');
  const containers = $derived(liquid || (filament && critical));
  // PART-06: values for the chosen category's parameter templates, by name.
  let paramValues = $state<Record<string, string>>({});
  // IPN-01: a material has no category; its pieces are filed when they're added (RAW-12).
  const categorized = $derived(kind !== 'raw');
  const templates = $derived(categoryId && categorized ? paramTemplates(tree.tree, categoryId) : []);

  const leaves = $derived(tree.tree.categories.filter((c) => tree.info[c.id]?.leaf));
  // IPN-01: the number is the same whatever the category, which is written beside it.
  const preview = $derived(
    !kind
      ? null
      : [kind === 'raw' ? tree.next_raw : kind === 'designed' ? (isMix ? tree.next_mix : tree.next_designed) : tree.next_catalogue, categorized && categoryId ? tree.info[categoryId]?.code : null]
          .filter(Boolean)
          .join(' · ') || null,
  );
  const suggested = $derived(suggestTracking(kind ?? 'catalogue', isMix, expectedQty.trim() ? Number(expectedQty) : null, expires));

  // Remembered on this device per workspace (create-a-catalog-part.md): a run of similar parts
  // shouldn't mean re-picking category and form every time. Kind is never pre-picked.
  const KEY = $derived(`procedures.newPart:${workspaceId}:${session.me?.id ?? ''}`);
  function lastChoice(): { categoryId?: string } {
    try {
      return JSON.parse(localStorage.getItem(KEY) ?? '{}');
    } catch {
      return {};
    }
  }

  $effect(() => {
    if (open) {
      const last = lastChoice();
      name = manufacturer = mpn = expectedQty = error = supplier = supplierUrl = price = '';
      packAmount = '1';
      pick = null;
      shape = null;
      pieceCat = '';
      density = perKg = spoolG = tare = '';
      critical = false;
      const remembered = last.categoryId && tree.info[last.categoryId]?.leaf ? last.categoryId : '';
      categoryId = category && tree.info[category]?.leaf ? category : remembered;
      expires = trackingTouched = false;
      paramValues = {};
      source = '';
    }
  });
  $effect(() => {
    if (!trackingTouched) tracking = suggested;
  });

  // RAW-16: before making a raw material, the ones that are probably it already (same shape, a
  // name that says the same material), so the team doesn't split its stock across two parts.
  type Similar = Awaited<ReturnType<ReturnType<typeof inventory>['similarMaterials']>>['parts'];
  let similar = $state<Similar | null>(null);
  let similarOk = $state('');
  let warnEl = $state<HTMLElement | null>(null);
  let formEl = $state<HTMLFormElement | null>(null);
  const similarKey = $derived(`${shape ?? ''}\n${name.trim().toLowerCase()}`);
  $effect(() => {
    void similarKey;
    similar = null;
  });
  $effect(() => {
    if (similar?.length) warnEl?.focus();
  });
  function useExisting(id: string) {
    open = false;
    router.go(`/w/${workspaceId}/parts/${id}`);
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!kind) return void (error = 'Choose Designed, Catalog, Raw material or Recipe.');
    if (kind === 'raw' && !shape) return void (error = 'Choose the material’s shape, Liquid or Filament.');
    if (!name.trim()) return void (error = 'Give the part a name.');
    if (categorized && !categoryId) return void (error = 'Pick a category. Parts go in the most specific ones (the leaves).');
    busy = true;
    error = '';
    try {
      const raw = kind === 'raw';
      if (raw && shape && similarOk !== similarKey) {
        const found = (await inventory(workspaceId).similarMaterials(name.trim(), shape)).parts;
        if (found.length) {
          similar = found;
          return;
        }
      }
      const { part } = await inventory(workspaceId).create({
        kind,
        name: name.trim(),
        category_id: raw ? pieceCat : categoryId,
        form,
        tracking: raw ? (filament && !critical ? 'none' : 'lot') : isMix ? 'none' : tracking,
        ...(raw
          ? {
              shape: pieceShape,
              factors: {
                ...(density.trim() ? (shape === 'sheet' ? { areal_density: density.trim() } : filament ? { linear_density: density.trim() } : { density: density.trim() }) : {}),
                ...(filament && spoolG.trim() ? { spool_mass: spoolG.trim() } : {}),
              },
              ...(containers && tare.trim() ? { tare: tare.trim() } : {}),
            }
          : {}),
        is_mix: isMix,
        source: isMix ? 'make' : source || null,
        manufacturer: kind === 'catalogue' ? manufacturer.trim() : '',
        mpn: kind === 'catalogue' ? mpn.trim() : '',
        parameters: templates.map((t) => ({ name: t.name, value: (paramValues[t.name] ?? '').trim(), unit: t.unit || null })).filter((p) => p.value),
      });
      localStorage.setItem(KEY, JSON.stringify({ categoryId }));
      // A liquid's price is per gram, like any measured part: set on its page or from a supplier.
      if (raw && !bulk && perKg.trim()) {
        try {
          await inventory(workspaceId).setField(part.id, 'est_price', perKg.trim());
        } catch (err) {
          toast(`Part created, but the price wasn’t saved: ${err instanceof Error ? err.message : String(err)}`, 'error');
        }
      }
      if (kind === 'catalogue' && supplier.trim()) {
        const unit = 'ea';
        try {
          await inventory(workspaceId).setField(part.id, 'suppliers', [
            {
              id: crypto.randomUUID(),
              supplier: supplier.trim(),
              sku: '',
              url: supplierUrl.trim(),
              pack_amount: packAmount.trim() || '1',
              pack_unit: unit,
              price_breaks: price.trim() ? [{ qty: '1', usd: price.trim() }] : [],
              currency: 'USD',
              moq: null,
              lead_days: null,
              revision_id: null,
              preferred: true,
            },
          ]);
        } catch (err) {
          // The part exists; say what didn't stick and let them fix it on its page.
          toast(`Part created, but the supplier wasn’t saved: ${err instanceof Error ? err.message : String(err)}`, 'error');
        }
      }
      open = false;
      router.go(`/w/${workspaceId}/parts/${part.id}`);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="New part">
  {#if !leaves.length}
    <p>This workspace has no categories yet. A workspace admin sets them up under <strong>Categories</strong>; every part number includes its category’s code.</p>
    <div class="row dialog-actions"><button class="button" onclick={() => (open = false)}>Close</button></div>
  {:else}
    <form class="stack" onsubmit={submit} bind:this={formEl}>
      <div class="stack-tight">
        <span class="small muted" id="kind-label">Kind</span>
        <div class="seg" role="group" aria-labelledby="kind-label">
          <button type="button" class="seg-btn" aria-pressed={pick === 'designed'} title="Something you design and make, counted in whole items: has revisions (A, B…) that are locked when released." onclick={() => (pick = 'designed')}>Designed</button>
          <button type="button" class="seg-btn" aria-pressed={pick === 'catalogue'} title="Something you buy as-is, counted in whole items: no revisions; a manufacturer and part number." onclick={() => (pick = 'catalogue')}>Catalog</button>
          <button type="button" class="seg-btn" aria-pressed={pick === 'raw'} title="Stock you cut parts from, each piece with its own size; or a liquid like resin, or 3D printer filament." onclick={() => (pick = 'raw')}>Raw material</button>
          <button type="button" class="seg-btn" aria-pressed={pick === 'recipe'} title="A liquid mix made inside whatever uses it: its ingredients and amounts, with revisions. Never stocked." onclick={() => (pick = 'recipe')}>Recipe</button>
        </div>
        <!-- Titles don't show on a phone; this says what the choice means. -->
        <span class="small muted">
          {#if pick === 'designed'}Something the team designs and makes, counted in whole items. It gets revisions (A, B…).
          {:else if pick === 'catalogue'}Something bought as-is and counted in whole items, with a manufacturer and part number. No revisions. A liquid you buy is a raw material.
          {:else if pick === 'raw'}Stock you cut parts from, like 6061 plate or 4130 tube, or bought by weight: a liquid like resin, or 3D printer filament. One part covers every size: each piece records its own, and cuts leave offcuts.
          {:else if pick === 'recipe'}A liquid mixed inside whatever uses it, like epoxy or propellant: its ingredients and amounts, with revisions (A, B…). Never stocked.
          {:else}Choose one; it can’t be changed later. <strong>Designed</strong>: the team designs and makes it, counted, with revisions (A, B…). <strong>Catalog</strong>: bought as-is and counted, no revisions. <strong>Raw material</strong>: stock you cut parts from, a liquid, or filament. <strong>Recipe</strong>: a liquid mixed inside what uses it, never stocked.{/if}
        </span>
      </div>
      <label>Name <input bind:value={name} maxlength="200" required /></label>
      {#if categorized}<CategoryPicker tree={tree.tree} bind:value={categoryId} />
      {:else if kind === 'raw'}
        <!-- RAW-12/13: a material has no category; its pieces are filed, here by default if one's given. -->
        <CategoryPicker tree={tree.tree} bind:value={pieceCat} label={bulk ? 'Stock filed under (optional)' : 'Pieces filed under (optional)'} anyLevel />
        <p class="small muted">A material has no category of its own: each lot is filed when it’s added. Pick one here and new stock goes there unless you choose another.</p>
      {/if}
      {#if preview}<p class="small">Will be <strong class="mono">{preview}</strong></p>{/if}
      {#if templates.length}
        <fieldset class="stack-tight">
          <legend class="small muted">Parameters this category asks for{templates.some((t) => t.required) ? '' : ' (optional)'}</legend>
          <div class="field-grid">
            {#each templates as t (t.name)}
              <label>{t.name}{t.unit ? ` (${t.unit})` : ''}{#if t.required}{` `}<span class="small muted">required</span>{/if} <input bind:value={paramValues[t.name]} maxlength="1000" required={t.required} /></label>
            {/each}
          </div>
        </fieldset>
      {/if}

      {#if kind === 'raw'}
        <div class="stack-tight">
          <span class="small muted" id="shape-label">Shape</span>
          <!-- One choice in one box: cut to size on the top row, bought by weight under a rule. -->
          <div class="seg shape-pick" role="group" aria-labelledby="shape-label">
            {#each SHAPES as sh (sh.value)}
              <button type="button" class="seg-btn shape-btn" aria-pressed={shape === sh.value} title={sh.help} onclick={() => (shape = sh.value)}><Icon name={sh.icon} size={20} /> {sh.label}</button>
            {/each}
            <span class="shape-rule" aria-hidden="true"></span>
            <button type="button" class="seg-btn bulk-btn" aria-pressed={liquid} title={LIQUID_HELP} onclick={() => (shape = 'liquid')}><Icon name="liquid" size={18} /> Liquid</button>
            <button type="button" class="seg-btn bulk-btn" aria-pressed={filament} title={FILAMENT_HELP} onclick={() => (shape = 'filament')}><Icon name="filament" size={18} /> Filament</button>
          </div>
          <span class="small muted">{liquid ? LIQUID_HELP : filament ? FILAMENT_HELP : pieceShape ? shapeInfo(pieceShape).help : 'It can’t be changed later. Stock cut to size is counted in pieces, each delivery a lot (LT1, LT2…); a liquid or filament is weighed.'}</span>
        </div>
        {#if liquid}
          <label>Density (g/mL) <input class="short" bind:value={density} inputmode="decimal" placeholder="e.g. 1.10" /></label>
          <span class="small muted">Optional: lets it be entered by volume. Its price per gram comes from a supplier or is set on its page.</span>
        {:else if filament}
          <div class="row wrap">
            <label class="grow">Grams per spool <input class="short" bind:value={spoolG} inputmode="decimal" placeholder="1000" /></label>
            <label class="grow">Grams per meter (g/m) <input class="short" bind:value={density} inputmode="decimal" placeholder="e.g. 2.98" /></label>
          </div>
          <span class="small muted">Both optional: a spool is 1 kg unless you say; grams per meter lets it be entered by length (1.75 mm PLA is about 2.98 g/m). Its price per gram comes from a supplier or is set on its page.</span>
          <label class="check-inline"><input type="checkbox" bind:checked={critical} data-testid="flight-critical" /> Flight-critical</label>
          <span class="small muted">{critical ? 'Each spool is its own lot (LT1, LT2…), used up and weighed on its own.' : 'Quantity only: just how many spools you have. Tick it for filament that goes into flight-critical parts.'}</span>
        {:else if shape}
          <div class="row wrap">
            <label class="grow">{shape === 'sheet' ? 'Areal density (g/m²)' : 'Density (g/cm³)'} <input class="short" bind:value={density} inputmode="decimal" placeholder={shape === 'sheet' ? 'e.g. 300' : 'e.g. 2.70'} /></label>
            <label class="grow">Price per kg (USD) <input class="short" bind:value={perKg} inputmode="decimal" placeholder="Optional" /></label>
          </div>
          <span class="small muted">Both optional: the density gives each piece’s mass, and with the price per kg, what a cut costs.</span>
        {/if}
        {#if containers}
          <label>Empty {liquid ? 'container' : 'spool'} weight (g) <input class="short" bind:value={tare} inputmode="decimal" placeholder="Optional" data-testid="new-tare" /></label>
          <span class="small muted">Lets a {liquid ? 'container' : 'spool'} be counted by weighing it whole: the app takes this off. Each one can have its own.</span>
        {/if}
      {/if}

      {#if kind === 'catalogue'}
        <div class="row wrap">
          <label class="grow">Manufacturer <input bind:value={manufacturer} maxlength="200" /></label>
          <label class="grow">Manufacturer part number <input bind:value={mpn} maxlength="200" /></label>
        </div>
        <fieldset class="stack-tight">
          <legend class="small muted">Where to buy it (optional)</legend>
          <div class="row wrap">
            <label class="grow">Supplier <input bind:value={supplier} maxlength="200" placeholder="e.g. Digi-Key" /></label>
            <label class="grow">Link <input bind:value={supplierUrl} type="url" maxlength="2000" placeholder="https://" /></label>
          </div>
          {#if supplier.trim()}
            <div class="row wrap">
              <label>Price (USD) <input class="short" bind:value={price} inputmode="decimal" placeholder="0.00" /></label>
              <label>For a pack of <span class="row"><input class="short" bind:value={packAmount} inputmode="decimal" /> ea</span></label>
            </div>
          {/if}
        </fieldset>
      {/if}

      {#if kind && kind !== 'raw' && !isMix}
      <details>
        <summary>Tracking: {TRACKING.find((t) => t.value === tracking)?.label}{tracking === suggested ? ' (suggested)' : ''}</summary>
        <div class="stack-tight">
          {#if kind === 'designed'}
            <label>How many do you expect to have? <input bind:value={expectedQty} inputmode="numeric" placeholder="e.g. 3" /></label>
          {:else}
            <label class="row"><input type="checkbox" bind:checked={expires} /> It expires, or it’s flight-critical</label>
          {/if}
          {#each TRACKING as t (t.value)}
            <label class="row">
              <input type="radio" name="tracking" value={t.value} checked={tracking === t.value} onchange={() => ((tracking = t.value), (trackingTouched = true))} />
              <span><strong>{t.label}</strong> <span class="small muted">{t.help}</span></span>
            </label>
          {/each}
          <label>
            Source
            <select bind:value={source}>
              <option value="">Not set</option>
              <option value="make">Make (built in-house)</option>
              <option value="buy">Buy</option>
            </select>
          </label>
        </div>
      </details>
      {/if}

      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if similar?.length}
        <div class="card stack-tight similar-warning" role="alert" tabindex="-1" bind:this={warnEl} data-testid="similar-materials">
          <strong>{similar.length === 1 ? 'A similar material already exists' : `${similar.length} similar materials already exist`}</strong>
          <span class="small muted">Use {similar.length === 1 ? 'it' : 'one of them'}, so the stock isn’t split across two parts?</span>
          <ul class="similar-list">
            {#each similar as s (s.id)}
              <li>
                <a href={`/w/${workspaceId}/parts/${s.id}`} onclick={(ev) => { ev.preventDefault(); useExisting(s.id); }}>
                  <span class="mono">{s.ipn}</span> {s.name}
                </a>{#if s.obsolete}<span class="small muted"> · obsolete</span>{/if}
              </li>
            {/each}
          </ul>
          <div class="row dialog-actions">
            <button type="button" class="button" onclick={() => (similar = null)}>Go back</button>
            <button type="button" class="button primary" disabled={busy} onclick={() => { similarOk = similarKey; similar = null; formEl?.requestSubmit(); }}>Create anyway</button>
          </div>
        </div>
      {:else}
        <div class="row dialog-actions">
          <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
          <button class="button primary" disabled={busy}>Create</button>
        </div>
      {/if}
    </form>
  {/if}
</Dialog>
