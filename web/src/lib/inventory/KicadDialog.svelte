<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import { inventory, type KicadPreview, type Part, type PartSummary, type Revision, type TreeResponse } from './api';
  import CategoryPicker from './CategoryPicker.svelte';

  // BOM-08: import a KiCad BOM export into a draft's BOM. Lines are matched to catalogue parts
  // by MPN (or by name for passives without one); the rest become new catalogue parts in one
  // category. Nothing changes until Import is pressed.
  let {
    open = $bindable(false),
    workspaceId,
    part,
    rev,
    tree,
    onapplied,
  }: { open: boolean; workspaceId: string; part: Part; rev: Revision; tree: TreeResponse; onapplied: (p: Part, s: PartSummary) => void } = $props();

  // svelte-ignore state_referenced_locally
  const api = inventory(workspaceId);
  let csv = $state('');
  let preview = $state<KicadPreview | null>(null);
  let category = $state('');
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (open) {
      csv = error = category = '';
      preview = null;
    }
  });

  async function pickFile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const f = input.files?.[0];
    if (!f) return;
    if (f.size > 250_000) return void (error = 'That file is too large for a BOM (250 KB at most).');
    csv = await f.text();
    await check();
  }

  async function check() {
    busy = true;
    error = '';
    try {
      preview = await api.kicadPreview(part.id, rev.id, csv);
    } catch (e) {
      preview = null;
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function apply() {
    busy = true;
    error = '';
    try {
      const r = await api.kicadApply(part.id, rev.id, csv, category || null);
      onapplied(r.part, r.summary);
      open = false;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Import a KiCad BOM">
  <div class="stack">
    <p class="small">In KiCad’s schematic editor, use <em>Tools › Generate Bill of Materials</em> and export CSV. Lines with an MPN are matched by it; the rest by value and footprint. Do-not-populate parts are skipped.</p>
    <label>
      BOM file (CSV)
      <input type="file" accept=".csv,text/csv,text/plain" onchange={pickFile} />
    </label>

    {#if preview}
      <div class="table-wrap">
        <table class="bom-table">
          <thead><tr><th scope="col">Refs</th><th scope="col">Qty</th><th scope="col">Becomes</th></tr></thead>
          <tbody>
            {#each preview.lines as l, i (i)}
              <tr>
                <td class="small">{l.line.refs.join(', ')}</td>
                <td>{l.line.qty}</td>
                <td>
                  {#if l.match}<span class="mono small">{l.match.ipn}</span> {l.match.name}{:else}<span class="tag tag-draft">New</span> {l.new_name}{#if l.line.mpn} <span class="small muted">({l.line.mpn})</span>{/if}{/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if preview.to_create}
        <p class="small">{preview.to_create} new catalogue part{preview.to_create === 1 ? '' : 's'} will be created. Choose their category:</p>
        <CategoryPicker tree={tree.tree} bind:value={category} label="Category for new parts" />
      {/if}
      <p class="small muted">Lines for parts already in this BOM have their quantity and reference designators replaced; the others are added.</p>
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy || !preview || (preview.to_create > 0 && !category)} onclick={apply}>Import {preview ? preview.lines.length : ''} lines</button>
    </div>
  </div>
</Dialog>
