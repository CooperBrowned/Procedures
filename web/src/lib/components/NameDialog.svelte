<script lang="ts">
  import Dialog from './Dialog.svelte';

  // A one-field form for creating or renaming things.
  let {
    open = $bindable(false),
    title,
    label,
    initial = '',
    submitLabel = 'Save',
    maxlength = 200,
    onsubmit,
  }: {
    open: boolean;
    title: string;
    label: string;
    initial?: string;
    submitLabel?: string;
    maxlength?: number;
    onsubmit: (value: string) => Promise<void>;
  } = $props();

  let value = $state('');
  let error = $state('');
  let busy = $state(false);

  $effect(() => {
    if (open) {
      value = initial;
      error = '';
    }
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = '';
    try {
      await onsubmit(value);
      open = false;
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open {title}>
  <form class="stack" onsubmit={submit}>
    <label>
      {label}
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value {maxlength} required autofocus />
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row">
      <button class="button primary" disabled={busy}>{submitLabel}</button>
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
    </div>
  </form>
</Dialog>
