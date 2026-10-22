<script lang="ts">
  import type { Snippet } from 'svelte';

  // Modal built on <dialog>: focus trapping, Escape to close and a11y roles come from the browser.
  let { open = $bindable(false), title, children }: { open: boolean; title: string; children: Snippet } = $props();

  let el: HTMLDialogElement | undefined = $state();
  // Unique per dialog, so a confirmation stacked over another dialog is announced correctly.
  const titleId = $props.id();

  $effect(() => {
    if (!el) return;
    if (open && !el.open) {
      el.showModal();
      // Start where the user will act: an [autofocus] control, else the first field.
      queueMicrotask(() => {
        const target =
          el?.querySelector<HTMLElement>('.dialog-body [data-autofocus]') ??
          el?.querySelector<HTMLElement>('.dialog-body :is(input:not([type=hidden]):not([type=radio]):not([type=checkbox]), select, textarea):not([disabled])');
        target?.focus();
      });
    }
    if (!open && el.open) el.close();
  });
</script>

<dialog bind:this={el} class="dialog" aria-labelledby={titleId} onclose={() => (open = false)}>
  {#if open}
    <div class="dialog-head">
      <h2 id={titleId}>{title}</h2>
    </div>
    <div class="dialog-body stack">
      {@render children()}
    </div>
    <!-- Last in tab order, shown top right. -->
    <button class="button icon dialog-close" aria-label="Close" onclick={() => (open = false)}>×</button>
  {/if}
</dialog>
