<script lang="ts">
  import { importFile, ImportFailed, type ImportError } from '../exchange';
  import { router } from '../router.svelte';
  import { feedback } from '../ui/feedback.svelte';
  import Dialog from './Dialog.svelte';

  // EXP-04..06: import an exported procedure as a new procedure with a Rev A draft.
  let {
    open = $bindable(false),
    workspaceId = null,
    categoryId = null,
  }: { open: boolean; workspaceId?: string | null; categoryId?: string | null } = $props();

  let file = $state<File | null>(null);
  let busy = $state(false);
  let error = $state('');
  let errors = $state<ImportError[]>([]);

  $effect(() => {
    if (open) {
      file = null;
      error = '';
      errors = [];
    }
  });

  async function go(e: SubmitEvent) {
    e.preventDefault();
    if (!file) return;
    busy = true;
    error = '';
    errors = [];
    try {
      const r = await importFile(file, workspaceId, categoryId);
      open = false;
      feedback.toast(r.missing ? `Imported. ${r.missing} image${r.missing === 1 ? ' was' : 's were'} missing from the file.` : 'Imported as a new procedure.');
      router.go(`/p/${r.id}/rev/${r.letter}`);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
      errors = err instanceof ImportFailed ? err.errors : [];
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title="Import a procedure">
  <form class="stack" onsubmit={go}>
    <p class="muted small">Choose a procedure exported from this app (.zip or .md). It becomes a new procedure with Rev A as a draft you can review before locking.</p>
    <label>
      File
      <input type="file" accept=".zip,.md,application/zip,text/markdown" onchange={(e) => (file = (e.currentTarget as HTMLInputElement).files?.[0] ?? null)} />
    </label>
    {#if error}
      <div class="banner banner-error" role="alert">
        <p>{error}</p>
        {#if errors.length}
          <ul class="small">
            {#each errors as e, i (i)}<li>Line {e.line}: {e.message}</li>{/each}
          </ul>
        {/if}
      </div>
    {/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy || !file}>{busy ? 'Importing…' : 'Import'}</button>
    </div>
  </form>
</Dialog>
