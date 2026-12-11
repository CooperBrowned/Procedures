<script lang="ts">
  import type { ExportFormat } from '../exchange';
  import { feedback } from '../ui/feedback.svelte';
  import Dialog from './Dialog.svelte';

  // EXP-03: one place to choose the format; the zip is the default because it works offline.
  let { open = $bindable(false), title, run }: { open: boolean; title: string; run: (format: ExportFormat) => Promise<void> } = $props();

  let format = $state<ExportFormat>('zip');
  let busy = $state(false);

  async function go(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    // attempt() gives back undefined on failure, and run() returns nothing, so say it worked.
    const ok = await feedback.attempt(() => run(format).then(() => true));
    busy = false;
    if (ok !== undefined) open = false;
  }
</script>

<Dialog bind:open {title}>
  <form class="stack" onsubmit={go}>
    <fieldset class="stack-tight">
      <legend class="sr-only">Format</legend>
      <label class="row">
        <input type="radio" name="format" value="zip" bind:group={format} />
        <span><strong>Markdown with images (.zip)</strong><br /><span class="muted small">Opens anywhere, including offline. Can be imported again.</span></span>
      </label>
      <label class="row">
        <input type="radio" name="format" value="md" bind:group={format} />
        <span><strong>Markdown only (.md)</strong><br /><span class="muted small">Images stay as links into this app, so viewers need access.</span></span>
      </label>
    </fieldset>
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy}>{busy ? 'Preparing…' : 'Download'}</button>
    </div>
  </form>
</Dialog>
