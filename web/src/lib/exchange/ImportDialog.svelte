<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { childrenOf, inventory, locationOptions, pathOf, type ImportResult, type Location, type TreeResponse } from '../inventory/api';
  import { toast } from '../ui/feedback.svelte';
  import { parseCsv } from './csv';
  import { FIELDS, guess, mapRows, PRESETS, type Field, type Mapping } from './presets';

  // TRC-06: parts and opening stock from a spreadsheet. Map columns, check every row on the
  // server, and only then import; one bad row means nothing is made.
  let { open = $bindable(false), workspaceId, tree, ondone }: { open: boolean; workspaceId: string; tree: TreeResponse; ondone?: () => void } = $props();

  let presetId = $state('generic');
  let fileName = $state('');
  let headers = $state<string[]>([]);
  let rows = $state<string[][]>([]);
  let mapping = $state<Mapping>({} as Mapping);
  let categoryMap = $state<Record<string, string>>({});
  let defaultCategory = $state('');
  let defaultLocation = $state('');
  let locations = $state<Location[]>([]);
  let result = $state<ImportResult | null>(null);
  let busy = $state(false);
  let error = $state('');

  const preset = $derived(PRESETS.find((p) => p.id === presetId)!);
  const leaves = $derived(
    tree.tree.categories
      .filter((c) => !childrenOf(tree.tree, c.id).length)
      .map((c) => ({ id: c.id, label: `${tree.info[c.id]?.prefix ?? ''} — ${pathOf(tree.tree, c.id).map((x) => x.name).join(' › ')}` }))
      .sort((a, b) => a.label.localeCompare(b.label)),
  );
  const locOptions = $derived(locationOptions(locations));
  const mapped = $derived(rows.length ? mapRows(preset, headers, rows, mapping) : []);
  const categoryValues = $derived([...new Set(mapped.map((r) => r.category ?? '').filter((v) => v))].slice(0, 200));

  $effect(() => {
    if (!open) return;
    untrack(() => {
      presetId = 'generic';
      fileName = '';
      headers = [];
      rows = [];
      categoryMap = {};
      defaultCategory = '';
      defaultLocation = '';
      result = null;
      error = '';
      inventory(workspaceId)
        .locations()
        .then((l) => (locations = l.locations.map((x) => x.location)))
        .catch(() => {});
    });
  });

  async function pick(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!f) return;
    error = '';
    result = null;
    if (f.size > 5 * 1024 * 1024) {
      error = 'That file is over 5 MB; split it into smaller imports.';
      return;
    }
    const all = parseCsv(await f.text());
    if (all.length < 2) {
      error = 'That file has no rows under its headings.';
      return;
    }
    fileName = f.name;
    headers = all[0]!;
    rows = all.slice(1);
    mapping = guess(preset, headers);
  }

  function choosePreset(id: string) {
    presetId = id;
    if (headers.length) mapping = guess(preset, headers);
    result = null;
  }

  function body(apply: boolean) {
    const categories = Object.fromEntries(Object.entries(categoryMap).filter(([, v]) => v));
    return {
      rows: mapped as Record<string, string>[],
      apply,
      categories,
      ...(defaultCategory ? { category_id: defaultCategory } : {}),
      ...(defaultLocation ? { location_id: defaultLocation } : {}),
    };
  }

  async function check() {
    busy = true;
    error = '';
    try {
      const r = await inventory(workspaceId).importRows(body(false));
      if (!r.ok && !r.body.errors) error = r.body.error ?? 'The import was refused.';
      result = r.body.errors || r.body.rows ? r.body : null;
    } finally {
      busy = false;
    }
  }

  async function apply() {
    busy = true;
    error = '';
    try {
      const r = await inventory(workspaceId).importRows(body(true));
      if (!r.ok) {
        result = r.body.errors ? r.body : result;
        error = r.body.errors ? '' : (r.body.error ?? 'The import was refused.');
        return;
      }
      toast(`Imported: ${r.body.created ?? 0} new part${r.body.created === 1 ? '' : 's'}, ${r.body.stocked ?? 0} stock entr${r.body.stocked === 1 ? 'y' : 'ies'}.`);
      open = false;
      ondone?.();
    } finally {
      busy = false;
    }
  }

  const sample = (f: Field) => (mapping[f] >= 0 ? (rows[0]?.[mapping[f]] ?? '') : '');
  const invalidate = () => (result = null);
</script>

<Dialog bind:open title="Import parts and stock from CSV">
  <div class="stack import-dialog">
    <label>
      What kind of file
      <select value={presetId} onchange={(e) => choosePreset((e.currentTarget as HTMLSelectElement).value)}>
        {#each PRESETS as p (p.id)}<option value={p.id}>{p.label}</option>{/each}
      </select>
    </label>
    <p class="small muted">{preset.hint}</p>
    <label>
      CSV file
      <input type="file" accept=".csv,.tsv,.txt,text/csv" onchange={pick} />
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if headers.length}
      <p class="small">{fileName}: {rows.length} row{rows.length === 1 ? '' : 's'}. Row 1 is the headings, so the first part is row 2.</p>
      {#if rows.length > 5000}
        <p class="notice small" role="alert">One import takes at most 5,000 rows. Split the file.</p>
      {:else if rows.length > 2500}
        <p class="notice small">
          A big import. On Cloudflare’s free plan about 5,000 rows can be imported a day (each row writes about 19 database rows, and the plan allows 100,000 a day for
          everything). Split bigger files and import them on different days.
        </p>
      {/if}
      <details open>
        <summary>Columns</summary>
        <table class="bom-table import-map">
          <thead><tr><th>Field</th><th>Column</th><th>First row</th></tr></thead>
          <tbody>
            {#each FIELDS as [f, label] (f)}
              <tr>
                <td>{label}</td>
                <td>
                  <select aria-label={`Column for ${label}`} bind:value={mapping[f]} onchange={invalidate}>
                    <option value={-1}>—</option>
                    {#each headers as h, i (i)}<option value={i}>{h || `Column ${i + 1}`}</option>{/each}
                  </select>
                </td>
                <td class="small mono">{sample(f)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </details>

      {#if categoryValues.length}
        <fieldset class="stack-tight">
          <legend>Categories</legend>
          <p class="small muted">Choose where each of the file’s categories goes. Blank ones are matched by name or code.</p>
          {#each categoryValues as v (v)}
            <label>
              {v}
              <select bind:value={categoryMap[v]} onchange={invalidate}>
                <option value="">Match by name</option>
                {#each leaves as l (l.id)}<option value={l.id}>{l.label}</option>{/each}
              </select>
            </label>
          {/each}
        </fieldset>
      {/if}
      <label>
        Category for rows without one
        <select bind:value={defaultCategory} onchange={invalidate}>
          <option value="">None</option>
          {#each leaves as l (l.id)}<option value={l.id}>{l.label}</option>{/each}
        </select>
      </label>
      <label>
        Location for stock without one
        <select bind:value={defaultLocation} onchange={invalidate}>
          <option value="">None</option>
          {#each locOptions as o (o.id)}<option value={o.id}>{o.label}</option>{/each}
        </select>
      </label>

      {#if result?.errors?.length}
        <div class="notice stack-tight" role="alert">
          <strong>{result.errors.length} row{result.errors.length === 1 ? '' : 's'} can’t be imported. Nothing has been made; fix these and check again.</strong>
          <ul class="small import-errors">
            {#each result.errors.slice(0, 100) as e (e.row)}<li>Row {e.row}: {e.error}</li>{/each}
          </ul>
        </div>
      {:else if result}
        <p class="small" role="status">
          Every row checks out: {result.rows.filter((r) => !r.part.existing && r.part.category_id).length} new parts, {result.rows.filter((r) => r.qty).length} with stock,
          {result.rows.filter((r) => r.part.existing).length} adding to parts already here.
        </p>
      {/if}

      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button type="button" class="button" disabled={busy || !rows.length} onclick={check}>Check rows</button>
        <button type="button" class="button primary" disabled={busy || !result || !!result.errors?.length} onclick={apply}>Import {rows.length} row{rows.length === 1 ? '' : 's'}</button>
      </div>
    {/if}
  </div>
</Dialog>
