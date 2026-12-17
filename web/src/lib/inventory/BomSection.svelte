<script lang="ts">
  import BlankForm from './BlankForm.svelte';
  import BuildCheck from './BuildCheck.svelte';
  import { blankText } from './raw';
  import { onDestroy } from 'svelte';
  import { navigate } from '../router.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import { grams, inventory, shiftDecimal, splitQty, unitMoney, type BomView, type BomViewLine, type LineFlag, type LineIn, type Part, type PartSummary, type Revision, type TreeResponse } from './api';
  import KicadDialog from './KicadDialog.svelte';
  import Menu from '../components/Menu.svelte';
  import type { InventoryLive } from './live.svelte';
  import PartPicker from './PartPicker.svelte';
  import SplitForm from './SplitForm.svelte';

  // §25: a designed revision's BOM. Read-only when locked; a draft is edited as a whole list
  // (one editor at a time, PART-22) and every change is checked again by the server (SEC-04).
  let {
    live,
    workspaceId,
    part,
    rev,
    tree,
    editable,
    onchange,
    onedit,
  }: {
    live: InventoryLive;
    workspaceId: string;
    part: Part;
    rev: Revision;
    tree: TreeResponse;
    /** Edit mode is on, the user can edit, and the revision is a draft. */
    editable: boolean;
    onchange: (p: Part, s: PartSummary) => void;
    /** Shown as Edit BOM when not editing (edit-a-bom.md). */
    onedit?: () => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  const api = inventory(workspaceId);
  let view = $state<BomView | null>(null);
  let error = $state('');
  let busy = $state(false);
  let importing = $state(false);
  let openLine = $state<string | null>(null);
  // RAW-09: a raw material being added waits for its blank size.
  let pendingRaw = $state<PartSummary | null>(null);

  const field = $derived(`bom:${rev.id}`);
  const lockedBy = $derived(live.heldByOther(field));
  const canWrite = $derived(editable && !rev.locked && !lockedBy);
  const unit = $derived(rev.form === 'liquid' || rev.form === 'filament' ? 'g' : rev.form === 'length' ? 'm' : rev.form === 'area' ? 'm²' : 'ea');
  // BOM-04: a mix's recipe is per one canonical unit; grams read better per kg.
  const perKg = $derived(part.is_mix && unit === 'g');

  async function load() {
    try {
      view = await api.bom(part.id, rev.id);
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    // Reload whenever this revision's lines change (ours, or pushed live from someone else).
    void [rev.id, JSON.stringify(rev.bom)];
    load();
  });

  // PART-22: hold the BOM's lease while editing it.
  let heartbeat: ReturnType<typeof setInterval> | null = null;
  function takeLease() {
    if (heartbeat || !canWrite) return;
    live.lease(part.id, field);
    heartbeat = setInterval(() => live.lease(part.id, field), 10_000);
  }
  function dropLease() {
    if (!heartbeat) return;
    clearInterval(heartbeat);
    heartbeat = null;
    live.release(part.id, field);
  }
  $effect(() => {
    if (!editable) dropLease();
  });
  onDestroy(dropLease);

  const flagged = $derived(view?.lines.filter((l) => l.flags.some((f) => f.flag !== 'unlocked')) ?? []);
  const flagText = (f: LineFlag) =>
    f.flag === 'superseded' ? `Rev ${f.detail} is out` : f.flag === 'obsolete' ? 'Obsolete' : f.flag === 'void' ? 'Void' : 'Draft revision';

  const toIn = (l: BomViewLine, patch: Partial<LineIn> = {}): LineIn => ({
    id: l.line.id,
    child_part_id: l.line.child_part_id,
    child_revision_id: l.line.child_revision_id,
    qty: l.line.qty,
    ref_des: l.line.ref_des,
    notes: l.line.notes,
    substitutes: l.line.substitutes,
    ...(l.line.blank ? { blank: l.line.blank } : {}),
    ...(l.line.used_up ? { used_up: true } : {}),
    ...(l.line.split ? { split: l.line.split } : {}),
    ...patch,
  });

  async function save(lines: LineIn[]) {
    busy = true;
    try {
      const r = await api.setBom(part.id, rev.id, lines);
      onchange(r.part, r.summary);
      error = '';
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
      await load();
    } finally {
      busy = false;
    }
  }

  function update(i: number, patch: Partial<LineIn>) {
    if (!view) return;
    const cur = view.lines[i]!;
    const next = toIn(cur, patch);
    if (JSON.stringify(next) === JSON.stringify(toIn(cur))) return;
    save(view.lines.map((l, j) => (j === i ? next : toIn(l))));
  }

  function setQty(i: number, text: string) {
    const l = view?.lines[i];
    if (!l) return;
    const split = splitQty(text);
    // A mix's recipe is entered per kg but stored per g.
    const qty = perKg ? shiftDecimal(split.qty, -3) : split.qty;
    if (qty === l.line.qty && (!split.unit || split.unit === l.child?.unit)) return;
    update(i, { qty, unit: split.unit });
  }

  function remove(i: number) {
    if (view) save(view.lines.filter((_, j) => j !== i).map((l) => toIn(l)));
  }

  function add(p: PartSummary) {
    if (!view) return;
    if (p.kind === 'raw' && p.shape) return void (pendingRaw = p);
    save([...view.lines.map((l) => toIn(l)), { child_part_id: p.id, qty: '1' }]);
  }

  function addRaw(p: PartSummary, blank: NonNullable<LineIn['blank']>, qty: string) {
    if (!view) return;
    pendingRaw = null;
    save([...view.lines.map((l) => toIn(l)), { child_part_id: p.id, qty, blank }]);
  }

  async function bump(lineId?: string) {
    busy = true;
    try {
      const r = await api.bump(part.id, rev.id, lineId);
      onchange(r.part, r.summary);
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
    } finally {
      busy = false;
    }
  }

  const k = (v: string) => shiftDecimal(v, 3);
  const qtyText = (l: BomViewLine) => {
    // BOM-11: a split line is one of the child, giving `per` of this part.
    if (l.line.split) return `1 gives ${l.line.split.per}`;
    if (l.line.blank) return `${l.line.qty} ${l.line.qty === '1' ? 'blank' : 'blanks'}`;
    const q = perKg ? k(l.line.qty) : l.line.qty;
    return l.child && l.child.unit !== 'ea' ? `${q} ${l.child.unit}` : q;
  };

  function download(url: string) {
    const a = document.createElement('a');
    a.href = url;
    a.download = '';
    a.click();
  }
</script>

<section class="stack bom" aria-labelledby="bom-heading" data-section="bom-heading">
  <div class="row wrap bom-head">
    <h2 class="grow" id="bom-heading">Bill of materials</h2>
    <div class="row wrap">
    {#if onedit}<button class="button small" onclick={onedit}>{rev.locked ? 'Change BOM…' : 'Edit BOM'}</button>{/if}
    <!-- Rarely used: downloads and the KiCad import stay out of the way. -->
    {#if view?.lines.length || canWrite}
    <Menu
      label="More BOM actions"
      items={[
        { label: 'Download CSV (indented)', onselect: () => download(api.bomCsvUrl(part.id, rev.id, 'indented')), hidden: !view?.lines.length },
        { label: 'Download CSV (flat)', onselect: () => download(api.bomCsvUrl(part.id, rev.id, 'flat')), hidden: !view?.lines.length },
        { label: 'Import from KiCad…', onselect: () => (importing = true), hidden: !canWrite },
      ]}
    />
    {/if}
    </div>
  </div>
  {#if part.is_mix}<p class="small muted">A recipe’s BOM is its ingredients for 1 {unit === 'g' ? 'g (shown per kg)' : unit}. Using the recipe in another BOM scales it.</p>{/if}
  {#if lockedBy && editable}<p class="small lease-note" aria-live="polite">✎ {lockedBy.name} is editing this BOM…</p>{/if}

  {#if !view}
    {#if error}<p class="error" role="alert">{error}</p>{:else}<p class="muted small">Loading…</p>{/if}
  {:else}
    {#if !rev.locked && flagged.length}
      <div class="notice stack-tight" role="status">
        <strong>{flagged.length} line{flagged.length === 1 ? ' needs' : 's need'} a look</strong>
        <ul class="small">
          {#each flagged as l (l.line.id)}<li>{l.child?.name}: {l.flags.filter((f) => f.flag !== 'unlocked').map(flagText).join(', ')}</li>{/each}
        </ul>
        {#if canWrite && flagged.some((l) => l.flags.some((f) => f.flag === 'superseded'))}
          <div><button class="button small" disabled={busy} onclick={() => bump()}>Bump all to latest</button></div>
        {/if}
      </div>
    {/if}

    {#if view.lines.length === 0}
      <p class="card empty muted">{canWrite ? 'No lines yet. Add parts below, or import a KiCad BOM.' : 'No lines.'}</p>
    {:else}
      <div class="table-wrap card" onfocusin={takeLease}>
        <table class="bom-table">
          <thead>
            <tr>
              <th scope="col">Part</th>
              <th scope="col">Qty{perKg ? ' per kg' : ''}</th>
              <th scope="col">Ref des</th>
              <th scope="col" class="num">Cost</th>
              <th scope="col" class="num">Mass</th>
              {#if canWrite}<th scope="col"><span class="sr-only">Actions</span></th>{/if}
            </tr>
          </thead>
          <tbody>
            {#each view.lines as l, i (l.line.id)}
              <tr>
                <td>
                  <a href={`/w/${workspaceId}/parts/${l.line.child_part_id}${l.child?.letter ? `?rev=${l.child.letter}` : ''}`} onclick={navigate}>
                    <span class="mono small">{l.child?.ipn}</span><br />{l.child?.name ?? 'Unknown part'}
                  </a>
                  {#each l.flags as f (f.flag)}
                    <span class="tag" class:tag-warn={f.flag !== 'unlocked'} class:tag-draft={f.flag === 'unlocked'}>{flagText(f)}</span>
                  {/each}
                  {#if canWrite && l.flags.some((f) => f.flag === 'superseded') && l.child?.latest}
                    <button class="button small" disabled={busy} onclick={() => bump(l.line.id)}>Use Rev {l.child.latest.letter}</button>
                  {/if}
                  {#if l.substitutes.length}<div class="small muted">Or: {l.substitutes.map((s) => s.name).join(', ')}</div>{/if}
                  {#if l.line.split}
                    <div class="small muted" data-testid="bom-split">
                      Split out of it: {l.line.split.per === '1' ? 'one' : l.line.split.per} from each, {l.line.split.share}% of its cost and mass
                    </div>
                  {:else if l.tracking === 'serial'}
                    <!-- BOM-10: a serial part is fitted (and can be removed again) or used up making this one. -->
                    {#if canWrite}
                      <select class="fit-choice small" aria-label={`How ${l.child?.name} goes into this part`} value={l.line.used_up ? 'used' : 'fitted'} onchange={(e) => update(i, { used_up: (e.currentTarget as HTMLSelectElement).value === 'used' })}>
                        <option value="fitted">Fitted: stays in it, can be removed</option>
                        <option value="used">Used up: becomes this part</option>
                      </select>
                    {:else}
                      <div class="small muted" data-testid="bom-fit">{l.line.used_up ? 'Used up making it' : 'Fitted into it'}</div>
                    {/if}
                  {/if}
                  {#if l.line.blank}
                    <div class="small row wrap blank-line">
                      <span data-testid="bom-blank">Blank {blankText(l.line.blank)}</span>
                      {#if canWrite}<button type="button" class="link-button" aria-label={`Edit blank for ${l.child?.name}`} aria-expanded={openLine === l.line.id} onclick={() => (openLine = openLine === l.line.id ? null : l.line.id)}>Change</button>{/if}
                    </div>
                  {/if}
                </td>
                <td data-label={`Qty${perKg ? ' per kg' : ''}`}>
                  {#if canWrite && !l.line.split}
                    <input class="qty-input" aria-label={`Quantity of ${l.child?.name}`} value={l.line.blank ? l.line.qty : qtyText(l)} onchange={(e) => setQty(i, (e.currentTarget as HTMLInputElement).value)} />
                  {:else}
                    {qtyText(l)}
                  {/if}
                </td>
                <td data-label="Ref des">
                  {#if canWrite}
                    <input aria-label={`Reference designators for ${l.child?.name}`} value={l.line.ref_des} maxlength="5000" onchange={(e) => update(i, { ref_des: (e.currentTarget as HTMLInputElement).value })} />
                  {:else}
                    <span class="small">{l.line.ref_des}</span>
                  {/if}
                </td>
                <td class="num" data-label="Cost">{#if l.ext_cost !== null}{unitMoney(perKg ? k(l.ext_cost) : l.ext_cost)}{:else}<span class="tag tag-warn" title="No price for this part">?</span>{/if}</td>
                <td class="num" data-label="Mass">{#if l.ext_mass !== null}{grams(perKg ? k(l.ext_mass) : l.ext_mass)}{:else}<span class="tag tag-warn" title="No mass for this part">?</span>{/if}</td>
                {#if canWrite}
                  <td class="row-actions">
                    <button class="button icon" aria-label={`More for ${l.child?.name}`} aria-expanded={openLine === l.line.id} onclick={() => (openLine = openLine === l.line.id ? null : l.line.id)}>⋯</button>
                    <button class="button icon" aria-label={`Remove ${l.child?.name}`} disabled={busy} onclick={() => remove(i)}>×</button>
                  </td>
                {/if}
              </tr>
              {#if canWrite && openLine === l.line.id}
                <tr class="line-details">
                  <td colspan="6">
                    <div class="stack-tight">
                      {#if l.line.blank && l.child?.shape}
                        <BlankForm shape={l.child.shape} name={l.child.name} blank={l.line.blank} qty={l.line.qty} saveLabel="Save blank" onsave={(blank, qty) => ((openLine = null), update(i, { blank, qty }))} />
                      {/if}
                      {#if l.child && !l.child.is_mix && !part.is_mix}
                        <SplitForm
                          {workspaceId}
                          partId={part.id}
                          child={{ id: l.child.id, name: l.child.name }}
                          split={l.line.split}
                          onsave={(split) => ((openLine = split ? null : openLine), update(i, split ? { split, qty: '1', used_up: false } : { split: null }))}
                        />
                      {/if}
                      <label class="small">Notes <input value={l.line.notes} maxlength="1000" onchange={(e) => update(i, { notes: (e.currentTarget as HTMLInputElement).value })} /></label>
                      <span class="small">Substitutes</span>
                      {#each l.substitutes as s (s.id)}
                        <div class="row small">
                          <span class="mono">{s.ipn}</span> {s.name}
                          <button class="button icon" aria-label={`Remove substitute ${s.name}`} onclick={() => update(i, { substitutes: l.line.substitutes.filter((x) => x !== s.id) })}>×</button>
                        </div>
                      {/each}
                      <PartPicker {workspaceId} label="Add a substitute" exclude={[part.id, l.line.child_part_id, ...l.line.substitutes]} onpick={(p) => update(i, { substitutes: [...l.line.substitutes, p.id] })} />
                    </div>
                  </td>
                </tr>
              {/if}
            {/each}
          </tbody>
          <tfoot>
            <tr>
              <th scope="row" colspan="3">Total{perKg ? ' per kg' : ''}</th>
              <!-- Nothing priced (or weighed) yet: "—", not a total of $0.00 that looks real. -->
              <td class="num"><strong>{!Number(view.total.cost) && view.total.missing_cost.length ? '—' : unitMoney(perKg ? k(view.total.cost) : view.total.cost)}</strong></td>
              <td class="num"><strong>{!Number(view.total.mass) && view.total.missing_mass.length ? '—' : grams(perKg ? k(view.total.mass) : view.total.mass)}</strong></td>
              {#if canWrite}<td></td>{/if}
            </tr>
          </tfoot>
        </table>
      </div>
      {#if view.total.missing_cost.length || view.total.missing_mass.length}
        <p class="small muted" data-testid="rollup-missing">
          {#if view.total.missing_cost.length}The cost leaves out {view.total.missing_cost.map((p) => p.name ?? p.id).join(', ')} (no price).{/if}
          {#if view.total.missing_mass.length}The mass leaves out {view.total.missing_mass.map((p) => p.name ?? p.id).join(', ')} (no mass).{/if}
        </p>
      {/if}
    {/if}

    {#if canWrite}
      <div onfocusin={takeLease}>
        <PartPicker {workspaceId} label="Add a part to the BOM" exclude={[part.id]} onpick={add} />
        {#if pendingRaw?.shape}
          {@const p = pendingRaw}
          <div class="card stack-tight">
            <strong class="small">{p.name} is raw material: what size is cut for this part?</strong>
            <BlankForm shape={p.shape!} name={p.name} saveLabel="Add to BOM" onsave={(b, q) => addRaw(p, b, q)} oncancel={() => (pendingRaw = null)} />
          </div>
        {/if}
      </div>
    {/if}
  {/if}  {#if !part.is_mix && !part.void}<BuildCheck {live} {workspaceId} partId={part.id} revId={rev.id} hasBom={!!view?.lines.length} />{/if}
</section>

{#if canWrite}
  <KicadDialog bind:open={importing} {workspaceId} {part} {rev} {tree} onapplied={onchange} />
{/if}
