<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { childrenOf, inventory, pathOf, type Bundle, type BundlePlan, type TreeResponse } from '../inventory/api';
  import { router } from '../router.svelte';
  import { toast } from '../ui/feedback.svelte';
  import { readBundle, uploadPhotos } from './bundle';

  // TRC-07: import a part bundle. Each new part gets a number here and needs a category;
  // catalogue parts already here (same MPN) are used instead of copied.
  let { open = $bindable(false), workspaceId, tree }: { open: boolean; workspaceId: string; tree: TreeResponse } = $props();

  let bundle = $state<Bundle | null>(null);
  let photos = $state<Map<string, Uint8Array>>(new Map());
  let plan = $state<BundlePlan | null>(null);
  let categories = $state<Record<string, string>>({});
  let busy = $state(false);
  let error = $state('');

  const leaves = $derived(
    tree.tree.categories
      .filter((c) => !childrenOf(tree.tree, c.id).length)
      .map((c) => ({ id: c.id, label: `${tree.info[c.id]?.prefix ?? ''} — ${pathOf(tree.tree, c.id).map((x) => x.name).join(' › ')}` }))
      .sort((a, b) => a.label.localeCompare(b.label)),
  );
  const ready = $derived(!!plan && plan.parts.every((p) => p.reuse || categories[p.id]));

  $effect(() => {
    if (!open) return;
    untrack(() => {
      bundle = null;
      plan = null;
      categories = {};
      error = '';
    });
  });

  async function pick(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!f) return;
    error = '';
    plan = null;
    try {
      const r = await readBundle(f);
      const res = await inventory(workspaceId).importBundle({ bundle: r.bundle });
      if (!res.body.parts) throw new Error(res.body.error ?? 'That bundle can’t be imported.');
      bundle = r.bundle;
      photos = r.photos;
      plan = res.body;
      categories = Object.fromEntries(res.body.parts.filter((p) => !p.reuse && p.suggested_category_id).map((p) => [p.id, p.suggested_category_id!]));
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  async function apply() {
    if (!bundle) return;
    busy = true;
    error = '';
    try {
      const missing = await uploadPhotos(workspaceId, bundle, photos);
      const res = await inventory(workspaceId).importBundle({ bundle, apply: true, categories });
      if (!res.ok) {
        error = res.body.error ?? 'The bundle was refused.';
        return;
      }
      toast(`Imported ${res.body.created} part${res.body.created === 1 ? '' : 's'}${res.body.reused ? `, using ${res.body.reused} already here` : ''}${missing ? `; ${missing} photo${missing === 1 ? '' : 's'} couldn’t be copied` : ''}.`);
      open = false;
      if (res.body.root) router.go(`/w/${workspaceId}/parts/${res.body.root}`);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Import a part bundle">
  <div class="stack">
    <label>
      Bundle (.zip)
      <input type="file" accept=".zip,.json,application/zip" onchange={pick} />
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if plan}
      <p class="small">
        From {plan.source.workspace_name || 'another workspace'}: {plan.parts.length} part{plan.parts.length === 1 ? '' : 's'}. New parts get numbers here, start as Rev A drafts, and keep a note of where they came from.
      </p>
      <ul class="list card bundle-parts">
        {#each plan.parts as p (p.id)}
          <li class="stack-tight">
            <div><span class="mono small">{p.ipn}</span> {p.name}</div>
            {#if p.reuse}
              <div class="small muted">Already here as <span class="mono">{p.reuse.ipn}</span> {p.reuse.name} (same MPN), so that part is used.</div>
            {:else}
              <label class="small">
                Category here{p.category.length ? ` (was ${p.category.join(' › ')})` : ''}
                <select bind:value={categories[p.id]} required>
                  <option value="">Choose…</option>
                  {#each leaves as l (l.id)}<option value={l.id}>{l.label}</option>{/each}
                </select>
              </label>
            {/if}
          </li>
        {/each}
      </ul>
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
        <button type="button" class="button primary" disabled={busy || !ready} onclick={apply}>Import</button>
      </div>
    {/if}
  </div>
</Dialog>
