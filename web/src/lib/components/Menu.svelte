<script lang="ts" module>
  export interface MenuItem {
    label: string;
    onselect: () => void;
    danger?: boolean;
    disabled?: boolean;
    hidden?: boolean;
  }
</script>

<script lang="ts">
  // The "More" menu: secondary actions in the same place on every page, phone or desktop.
  let { items, label = 'More actions', text = '⋯' }: { items: MenuItem[]; label?: string; text?: string } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let list: HTMLUListElement | undefined = $state();
  const visible = $derived(items.filter((i) => !i.hidden));

  $effect(() => {
    if (!open) return;
    list?.querySelector<HTMLButtonElement>('button:not([disabled])')?.focus();
    const onDown = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) open = false;
    };
    document.addEventListener('pointerdown', onDown);
    return () => document.removeEventListener('pointerdown', onDown);
  });

  function onKey(e: KeyboardEvent) {
    if (!open) return;
    const buttons = Array.from(list?.querySelectorAll<HTMLButtonElement>('button:not([disabled])') ?? []);
    const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'Escape') {
      open = false;
      root?.querySelector<HTMLButtonElement>('.menu-trigger')?.focus();
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      buttons[(i + 1) % buttons.length]?.focus();
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      buttons[(i - 1 + buttons.length) % buttons.length]?.focus();
    } else if (e.key === 'Home') {
      e.preventDefault();
      buttons[0]?.focus();
    } else if (e.key === 'End') {
      e.preventDefault();
      buttons.at(-1)?.focus();
    } else if (e.key === 'Tab') {
      open = false;
    }
  }
</script>

{#if visible.length > 0}
  <div class="menu" bind:this={root} onkeydown={onKey} role="presentation">
    <button class="button menu-trigger" aria-haspopup="menu" aria-expanded={open} aria-label={label} onclick={() => (open = !open)}>{text}</button>
    {#if open}
      <ul class="menu-list" role="menu" bind:this={list}>
        {#each visible as item (item.label)}
          <li role="none">
            <button
              role="menuitem"
              class="menu-item"
              class:danger={item.danger}
              disabled={item.disabled}
              onclick={() => {
                open = false;
                // Focus returns to ⋯, so a dialog opened from here gives it back on close.
                root?.querySelector<HTMLButtonElement>('.menu-trigger')?.focus();
                item.onselect();
              }}>{item.label}</button
            >
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}
