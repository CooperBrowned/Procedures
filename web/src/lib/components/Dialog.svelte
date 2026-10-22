<script lang="ts">
  import type { Snippet } from 'svelte';

  // Modal built on <dialog>: focus trapping, Escape to close and a11y roles come from the browser.
  let { open = $bindable(false), title, children }: { open: boolean; title: string; children: Snippet } = $props();

  let el: HTMLDialogElement | undefined = $state();

  $effect(() => {
    if (!el) return;
    if (open && !el.open) el.showModal();
    if (!open && el.open) el.close();
  });
</script>

<dialog bind:this={el} class="dialog" aria-labelledby="dialog-title" onclose={() => (open = false)}>
  {#if open}
    <div class="dialog-head">
      <h2 id="dialog-title">{title}</h2>
      <button class="button icon" aria-label="Close" onclick={() => (open = false)}>×</button>
    </div>
    <div class="dialog-body stack">
      {@render children()}
    </div>
  {/if}
</dialog>
