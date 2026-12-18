<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import { onDestroy } from 'svelte';
  import { isNoAccess, workspaces, type Member, type WorkspaceDetail } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import LabelDialog from '../lib/labels/LabelDialog.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { amountText, fullCode, hasContainers, inventory, itemName, money, runoutText, STATUS_LABEL, unitMoney, type ItemDetail, type ItemView, type Location, type StockItem, type StockOpName } from '../lib/inventory/api';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import LiveField from '../lib/inventory/LiveField.svelte';
  import PartPhotos from '../lib/inventory/PartPhotos.svelte';
  import StockHistory from '../lib/inventory/StockHistory.svelte';
  import Traceability from '../lib/exchange/Traceability.svelte';
  import StockOpDialog from '../lib/inventory/StockOpDialog.svelte';
  import { labelDetail, labelFields, pieceCode, sizeText } from '../lib/inventory/raw';
  import CutDialog from '../lib/inventory/CutDialog.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import PieceFiling from '../lib/inventory/PieceFiling.svelte';
  import type { YearTree } from '../lib/inventory/api';
  import { navigate, router } from '../lib/router.svelte';
  import { feedback } from '../lib/ui/feedback.svelte';

  // STK-02..12: one stock item: what it is, where, its contents (STK-10), every operation an
  // editor can do, and its history.
  let { id, itemId }: { id: string; itemId: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let detail = $state<ItemDetail | null>(null);
  let locations = $state<Location[]>([]);
  let members = $state<Member[]>([]);
  let error = $state('');
  let noAccess = $state(false);
  let op = $state<StockOpName | 'scrap' | 'damaged' | 'ok' | null>(null);

  // svelte-ignore state_referenced_locally
  const live = new InventoryLive(id);
  // svelte-ignore state_referenced_locally
  const api = inventory(id);
  onDestroy(() => live.close());
  // svelte-ignore state_referenced_locally
  live.view(itemId);

  async function load() {
    try {
      const [w, d, l] = await Promise.all([workspaces.get(id), api.item(itemId), api.locations()]);
      ws = w;
      detail = d;
      locations = l.locations.map((x) => x.location);
      error = '';
      workspaces.members(id).then((m) => (members = m)).catch(() => {});
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  savedFirst(load);
  const off = live.on({ stock: (_, items) => detail && (items.includes(itemId) || detail.contents.some((c) => items.includes(c.item.id))) && load(), locations: load });
  onDestroy(off);

  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));
  const it = $derived(detail?.item);
  const live_ = $derived(it && (it.status === 'ok' || it.status === 'damaged') && it.location_id);
  const u = $derived(detail?.unit && detail.unit !== 'ea' ? ` ${detail.unit}` : '');

  const save = (field: string) => async (value: unknown) => {
    await api.setItemField(itemId, field, value);
    await load();
  };
  const done = (items: StockItem[]) => {
    // A split makes a new item: say so, with a way to it (docs/ui-flows/stock/split-or-change-status.md).
    const split = items.find((x) => x.id !== itemId && x.part_id === it?.part_id);
    if (split) feedback.toast(`Split off ${split.qty}${u}`, 'info', { label: 'Open it', run: () => router.go(`/w/${id}/stock/${split.id}`) });
    else feedback.toast('Done');
    load();
  };
  let labelOpen = $state(false);
  // RAW-05: raw pieces are cut; the kerf is the part's.
  const raw = $derived(!!it?.size);
  // RAW-12: re-file a piece, or reserve it for the parts filed there.
  let filing = $state<{ tree: YearTree; category: string; reserved: boolean; error: string } | null>(null);
  let filingOpen = $state(false);
  async function openFiling() {
    const t = (await api.tree()).tree;
    const f = it?.filed;
    const own = detail?.part;
    const category = f && f.year === t.year ? f.category_id : own && own.year === t.year ? own.category_id : '';
    filing = { tree: t, category, reserved: !!f?.reserved && f.year === t.year, error: '' };
    filingOpen = true;
  }
  async function saveFiling(e: SubmitEvent) {
    e.preventDefault();
    if (!filing || !filing.category) return;
    try {
      await save('filed')({ year: filing.tree.year, category_id: filing.category, reserved: filing.reserved });
      filingOpen = false;
    } catch (err) {
      filing.error = err instanceof Error ? err.message : String(err);
    }
  }
  let cutOpen = $state(false);
  let kerf = $state<string | null>(null);
  async function startCut() {
    try {
      kerf = (await api.part(it!.part_id)).part.kerf ?? null;
    } catch {
      kerf = null;
    }
    cutOpen = true;
  }
  const pieces = (q: string) => `${q} piece${q === '1' ? '' : 's'}`;
</script>

{#snippet tree(list: ItemView[])}
  <ul class="contents-tree">
    {#each list as c (c.item.id)}
      <li>
        <a href={`/w/${id}/stock/${c.item.id}`} onclick={navigate}>{itemName(c)}</a> <span class="mono small muted">{c.ipn}</span>
        {#if c.contents?.length}{@render tree(c.contents)}{/if}
      </li>
    {/each}
  </ul>
{/snippet}

{#if noAccess}
  <section class="stack"><PageHeader title="No access" /><p>You’re not a member of this workspace, or it doesn’t exist.</p></section>
{:else if !detail || !it}
  <section class="stack"><LoadState {error} onretry={load} /></section>
{:else}
  <section class="stack">
    <PageHeader title={itemName(detail)}>
      {#snippet crumbs()}
        <nav class="crumbs small" aria-label="Location">
          <a href={`/w/${id}/stock`} onclick={navigate}>Stock</a> <span aria-hidden="true">›</span>
          {#if detail!.part}<a href={`/w/${id}/parts/${detail!.part.id}`} onclick={navigate}>{detail!.part.name}</a>{/if}
        </nav>
      {/snippet}
      {#snippet meta()}
        <span class="mono" data-testid="item-code">{fullCode(detail!)}</span>
        {#if it!.status !== 'ok'}<span class="tag" class:tag-warn={it!.status === 'damaged'}>{STATUS_LABEL[it!.status]}</span>{/if}
        {#if it!.serial}<span class="small muted">Serial numbers continue across revisions and never restart.</span>{/if}
      {/snippet}
      {#snippet actions()}
        <button class="button" onclick={() => (labelOpen = true)}>Label</button>
        {#if canEdit && live_}
          <!-- Use and Move are the item's two main actions; on a phone they sit above the tabs (navigation.md §6). -->
          <div class="phone-bar">
            {#if raw && it!.status !== 'damaged'}<button class="button primary" onclick={startCut}>Cut</button>{/if}
            {#if it!.status !== 'damaged'}<button class="button" onclick={() => (op = 'use-up')}>Use{raw ? ' whole' : ''}</button>{/if}
            <button class="button" class:primary={!raw} onclick={() => (op = 'move')}>Move</button>
            <Menu
            items={[
              { label: 'Count…', onselect: () => (op = 'adjust'), hidden: it!.tracking === 'serial' },
              { label: 'Split…', onselect: () => (op = 'split'), hidden: it!.tracking === 'serial' },
              { label: 'Install into…', onselect: () => (op = 'install'), hidden: it!.tracking !== 'serial' || it!.status !== 'ok' },
              { label: 'Mark damaged…', onselect: () => (op = 'damaged'), hidden: it!.status === 'damaged' },
              { label: 'Mark OK', onselect: () => (op = 'ok'), hidden: it!.status !== 'damaged' },
              { label: 'Open part', onselect: () => detail!.part && router.go(`/w/${id}/parts/${detail!.part.id}`), hidden: !detail!.part },
              { label: 'Change revision…', onselect: () => (op = 'revision'), hidden: !detail!.letter },
              { label: 'Scrap…', onselect: () => (op = 'scrap') },
            ]}
            />
          </div>
        {:else if canEdit && it!.status === 'installed'}
          <button class="button primary" onclick={() => (op = 'uninstall')}>Remove</button>
          {#if detail!.fitted_by_run}<button class="button" onclick={() => (op = 'used-up-in-run')}>Used up, not fitted</button>{/if}
        {/if}
      {/snippet}
    </PageHeader>
    {#if router.param('cut') && it!.size}
      {@const rest = router.param('rest')}
      <div class="notice row wrap" role="status" data-testid="offcut-note">
        <span class="grow">
          {#if router.param('cut') === 'kept'}
            Cut off and kept: a new piece of the lot, so give it its own label.
            {#if rest}What’s left of the piece you cut is a new piece too, and needs one as well: <a href={`/w/${id}/stock/${rest}?cut=1`} onclick={navigate}>open it</a>.{/if}
          {:else}
            This is what was left after the cut, a new piece of the lot. It can’t go back in the bin with the others, so give it its own label.
          {/if}
        </span>
        <button class="button primary small" onclick={() => (labelOpen = true)}>Print label</button>
      </div>
    {/if}
    <Dialog bind:open={filingOpen} title={`File ${itemName(detail)}`}>
      {#if filing}
        <form class="stack" onsubmit={saveFiling}>
          <PieceFiling tree={filing.tree} bind:category={filing.category} bind:reserved={filing.reserved} />
          {#if filing.error}<p class="error" role="alert">{filing.error}</p>{/if}
          <div class="row dialog-actions">
            <button type="button" class="button" onclick={() => (filingOpen = false)}>Cancel</button>
            <button class="button primary" disabled={!filing.category}>Save</button>
          </div>
        </form>
      {/if}
    </Dialog>
    <LabelDialog
      bind:open={labelOpen}
      workspaceId={id}
      title={`Label: ${itemName(detail)}`}
      records={[{ kind: 'item', id: it.id, ipn: detail.ipn, name: detail.part?.name ?? 'Part', code: pieceCode(it), ...labelFields(it, detail.filed_code), detail: labelDetail(it) }]}
    />

    <dl class="kv card">
      <dt>Quantity</dt><dd data-testid="item-qty">{raw ? pieces(it.qty) : detail.part?.form === 'filament' ? amountText(it.qty, detail.unit, detail.part) : `${it.qty}${u}`}</dd>
      {#if it.size}
        <dt>Size</dt><dd data-testid="item-size">{it.qty === '1' ? '' : 'Each '}{sizeText(it.size)}</dd>
        {#if detail.piece_mass}<dt>Mass</dt><dd>{Number(detail.piece_mass).toFixed(0)} g{it.qty === '1' ? '' : ' each'}</dd>{/if}
      {/if}
      {#if it.size || it.filed}
        <dt>Filed under</dt>
        <dd data-testid="item-filed">
          {detail.filed_names?.length ? detail.filed_names.join(' › ') : 'With its part'}{#if it.filed?.reserved}<span class="tag reserved">Reserved</span>{/if}
          {#if canEdit && it.status !== 'consumed' && it.status !== 'scrapped'}<button class="button small inline-edit" onclick={openFiling}>Change</button>{/if}
        </dd>
      {/if}
      <dt>Where</dt>
      <dd>
        {#if it.location_id}{detail.location?.join(' › ')}
        {:else if it.status === 'installed' && detail.installed_chain[0]}Installed in <a href={`/w/${id}/stock/${detail.installed_chain[0].item.id}`} onclick={navigate}>{itemName(detail.installed_chain[0])}</a> (removable)
        {:else if it.status === 'consumed'}Used up
        {:else}—{/if}
      </dd>
      {#if detail.part}
        <dt>Part</dt>
        <dd data-testid="item-part">
          <a href={`/w/${id}/parts/${detail.part.id}`} onclick={navigate}>{detail.part.name}</a>{#if detail.letter}{' · '}Rev {detail.letter}{/if}
          {#if canEdit && detail.letter && (it.status === 'ok' || it.status === 'damaged' || it.status === 'installed')}<button class="button small inline-edit" onclick={() => (op = 'revision')}>Change revision</button>{/if}
        </dd>
      {/if}
      {#if it.status !== 'consumed' && it.status !== 'scrapped' && !raw}
        <!-- STK-16: when this part revision (all of it, not just this item) runs out. -->
        <dt>Runs out</dt>
        <dd data-testid="runout">
          {runoutText(detail.runout)}{#if detail.part}{' · '}<a class="inline-link" href={`/w/${id}/stock/part/${detail.part.id}${it.revision_id ? `?rev=${it.revision_id}` : ''}`} onclick={navigate}>all {detail.letter ? `rev ${detail.letter} ` : ''}stock</a>{/if}
        </dd>
      {/if}
      {#if !it.unit_price && detail.est_price}<dt>Value</dt><dd data-testid="est-value">{unitMoney(detail.est_price)} per {raw ? 'piece' : (detail.unit ?? 'ea')} · {money(String(Number(detail.est_price) * Number(it.qty)))} in all <span class="small muted">(estimated: no price paid recorded)</span></dd>{/if}
      {#if it.unit_price}<dt>Unit price</dt><dd>{unitMoney(it.unit_price)} per {raw ? 'piece' : (detail.unit ?? 'ea')} · {money(String(Number(it.unit_price) * Number(it.qty)))} in all</dd>{/if}
      {#if it.made_by_run}<dt>Made by</dt><dd><a href={`/r/${it.made_by_run}`} onclick={navigate}>Run</a></dd>{/if}
    </dl>

    <div class="field-grid part-fields">
      <LiveField {live} partId={itemId} field="item:name" label="Name" value={it.name ?? ''} editable={canEdit} maxlength={100} onsave={(v) => save('name')(v)} />
      <LiveField {live} partId={itemId} field="item:supplier" label="Supplier" value={it.supplier ?? ''} editable={canEdit} onsave={(v) => save('supplier')(v)} />
      <LiveField {live} partId={itemId} field="item:supplier_lot" label="Supplier’s lot or serial" value={it.supplier_lot ?? ''} editable={canEdit} onsave={(v) => save('supplier_lot')(v)} />
      <LiveField {live} partId={itemId} field="item:expiry" label="Expires (YYYY-MM-DD)" value={it.expiry ?? ''} editable={canEdit} onsave={(v) => save('expiry')(v)} />
      {#if it.tracking === 'serial'}<LiveField {live} partId={itemId} field="item:mass" label="Measured mass (g)" value={it.mass ?? ''} editable={canEdit} inputmode="decimal" onsave={(v) => save('mass')(v)} />{/if}
      {#if detail.part && hasContainers(detail.part)}
        <!-- RAW-18: so it can be counted by weighing it whole. -->
        <LiveField {live} partId={itemId} field="item:tare" label={`Empty ${detail.part.form === 'filament' ? 'spool' : 'container'} weight (g)`} value={it.tare ?? ''} editable={canEdit} inputmode="decimal" placeholder="Not set" help="Taken off when it’s counted by weighing it whole." onsave={(v) => save('tare')(v)} />
      {/if}
      <LiveField {live} partId={itemId} field="item:unit_price" label="Unit price (USD)" value={it.unit_price ?? ''} editable={canEdit} inputmode="decimal" onsave={(v) => save('unit_price')(v)} />
    </div>
    <LiveField {live} partId={itemId} field="item:notes" label="Notes" value={it.notes} editable={canEdit} multiline maxlength={10000} onsave={(v) => save('notes')(v)} />

    {#if it.tracking === 'serial'}
      <h2>Contents</h2>
      {#if detail.contents.length}{@render tree(detail.contents)}{:else}<p class="muted small">Nothing installed in it.</p>{/if}
    {/if}

    <PartPhotos workspaceId={id} name={itemName(detail)} photos={it.photos} editable={canEdit} onsave={(list) => save('photos')(list)} />

    <h2>Traceability</h2>
    {#key itemId}<Traceability workspaceId={id} item={detail} />{/key}

    <h2>History</h2>
    <StockHistory workspaceId={id} rows={detail.history} {members} showItem={false} filename={`${itemName(detail)}-history.csv`} />
  </section>

  <StockOpDialog bind:op workspaceId={id} view={detail} {locations} ondone={done} />
  {#if raw}
    <!-- RAW-06: a cut from a lot of several makes a new piece; it opens, asking for its label. -->
    <CutDialog
      bind:open={cutOpen}
      workspaceId={id}
      view={detail}
      {kerf}
      ondone={(_, { kept, offcut }) =>
        kept
          ? router.go(`/w/${id}/stock/${kept.id}?cut=kept${offcut ? `&rest=${offcut.id}` : ''}`)
          : offcut
            ? router.go(`/w/${id}/stock/${offcut.id}?cut=1`)
            : load()}
    />
  {/if}
{/if}
