<script lang="ts">
  import type { Snippet } from 'svelte';

  // A list's filters, behind one button beside its search and order (Parts, Runs, Stock), so the
  // toolbar is the same everywhere: search, Filters (n), Sort. It closes on Escape or a tap
  // outside it, so it never sits over the list.
  let { count = 0, children }: { count?: number; children: Snippet } = $props();
  let el = $state<HTMLDetailsElement | null>(null);

  $effect(() => {
    const outside = (e: PointerEvent) => {
      if (el?.open && !el.contains(e.target as Node)) el.open = false;
    };
    const escape = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && el?.open) {
        el.open = false;
        el.querySelector('summary')?.focus();
      }
    };
    document.addEventListener('pointerdown', outside);
    document.addEventListener('keydown', escape);
    return () => {
      document.removeEventListener('pointerdown', outside);
      document.removeEventListener('keydown', escape);
    };
  });
</script>

<details class="filters-menu" bind:this={el}>
  <summary class="button">Filters{count ? ` (${count})` : ''}</summary>
  <div class="filters-panel stack-tight">{@render children()}</div>
</details>
