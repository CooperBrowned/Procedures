<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import { feedback } from './feedback.svelte';

  let acknowledged = $state(false);
  let open = $state(false);

  $effect(() => {
    open = feedback.confirmation !== null;
    acknowledged = false;
  });

  $effect(() => {
    // Closing the dialog by Escape or ✕ counts as cancel.
    if (!open && feedback.confirmation) feedback.answer(false);
  });

  const c = $derived(feedback.confirmation);
</script>

<Dialog bind:open title={c?.title ?? ''}>
  {#if c}
    {#if c.warning}<p class="big-warning" role="alert">{c.warning}</p>{/if}
    {#if c.message}<p class="pre">{c.message}</p>{/if}
    {#if c.acknowledge}
      <label class="row">
        <input type="checkbox" bind:checked={acknowledged} />
        {c.acknowledge}
      </label>
    {/if}
    <div class="row wrap dialog-actions">
      <button class="button" onclick={() => feedback.answer(false)}>{c.cancelLabel ?? 'Cancel'}</button>
      <button class="button {c.danger ? 'danger-solid' : 'primary'}" disabled={!!c.acknowledge && !acknowledged} onclick={() => feedback.answer(true)}>
        {c.confirmLabel ?? 'Confirm'}
      </button>
    </div>
  {/if}
</Dialog>

<div class="toasts" aria-live="polite">
  {#each feedback.toasts as t (t.id)}
    <div class="toast" class:toast-error={t.kind === 'error'} role={t.kind === 'error' ? 'alert' : 'status'}>
      <span class="grow">{t.message}</span>
      <button class="button icon" aria-label="Dismiss" onclick={() => feedback.dismiss(t.id)}>×</button>
    </div>
  {/each}
</div>
