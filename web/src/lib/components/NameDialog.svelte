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
    allowEmpty = false,
    suggested = false,
    onsubmit,
  }: {
    open: boolean;
    title: string;
    label: string;
    initial?: string;
    submitLabel?: string;
    maxlength?: number;
    /** For optional names: blank clears it. */
    allowEmpty?: boolean;
    /** `initial` is a suggestion for something new, not a current name: submit it unchanged too. */
    suggested?: boolean;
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
    const name = value.trim();
    if (!name && !allowEmpty) {
      error = `${label} can’t be blank.`;
      return;
    }
    if (!suggested && name === initial.trim()) {
      open = false; // nothing changed: no request, no audit entry
      return;
    }
    busy = true;
    error = '';
    try {
      await onsubmit(name);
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
      <input bind:value {maxlength} required={!allowEmpty} />
    </label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row dialog-actions">
      <button type="button" class="button" onclick={() => (open = false)}>Cancel</button>
      <button class="button primary" disabled={busy}>{submitLabel}</button>
    </div>
  </form>
</Dialog>
