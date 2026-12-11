<script lang="ts" module>
  export interface MenuItem {
    label: string;
    onselect: () => void;
    danger?: boolean;
    disabled?: boolean;
    hidden?: boolean;
    /** The item for where you already are (the workspace switcher's current workspace). */
    current?: boolean;
    /** A line above this item, to group the menu. */
    divider?: boolean;
    /** Quiet text after the label ("Only you", "3 members"). */
    note?: string;
    /** Put the note on its own line under the label (long notes, like an email address). */
    noteBelow?: boolean;
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';

  // The "More" menu: secondary actions in the same place on every page, phone or desktop. Also
  // the top bar's workspace switcher and account menu, with their own trigger (`trigger`).
  let {
    items,
    label = 'More actions',
    text = '⋯',
    trigger,
    triggerClass = '',
  }: { items: MenuItem[]; label?: string; text?: string; trigger?: Snippet; triggerClass?: string } = $props();

  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
  let list: HTMLUListElement | undefined = $state();
  const visible = $derived(items.filter((i) => !i.hidden));

  const EDGE = 8;

  // The list opens in the browser's top layer (a popover), so a scrolling box around ⋯ (the
  // editor's step list) can't cut it off. It's placed against the window: right-aligned under ⋯
  // when there's room, slid sideways to stay on screen (⋯ can sit at a phone's left edge), and
  // above ⋯ when there's no room below.
  function place() {
    if (!root || !list) return;
    const r = root.getBoundingClientRect();
    const w = list.offsetWidth;
    const h = list.offsetHeight;
    const vw = document.documentElement.clientWidth;
    const vh = window.innerHeight;
    const left = Math.max(EDGE, Math.min(r.right - w, vw - EDGE - w));
    let top = r.bottom + 6;
    // No room below: above ⋯ if it fits there, else as low as it can go and still be whole.
    if (top + h > vh - EDGE) top = r.top - 6 - h >= EDGE ? r.top - 6 - h : Math.max(EDGE, vh - EDGE - h);
    list.style.left = `${left}px`;
    list.style.top = `${top}px`;
    list.style.maxHeight = `${vh - 2 * EDGE}px`;
  }

  $effect(() => {
    if (!open || !list) return;
    try {
      list.showPopover?.();
    } catch {
      // already shown, or no popover support: it still opens as a fixed box
    }
    place();
    list.querySelector<HTMLButtonElement>('button:not([disabled])')?.focus();
    const onDown = (e: PointerEvent) => {
      if (root && !root.contains(e.target as Node)) open = false;
    };
    document.addEventListener('pointerdown', onDown);
    window.addEventListener('resize', place);
    // Any scrolling (the page, or a list ⋯ is in) keeps the menu attached to ⋯.
    window.addEventListener('scroll', place, true);
    return () => {
      document.removeEventListener('pointerdown', onDown);
      window.removeEventListener('resize', place);
      window.removeEventListener('scroll', place, true);
    };
  });

  function onKey(e: KeyboardEvent) {
    if (!open) return;
    const buttons = Array.from(list?.querySelectorAll<HTMLButtonElement>('button:not([disabled])') ?? []);
    const i = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'Escape') {
      open = false;
      root?.querySelector<HTMLButtonElement>('.menu-trigger, .menu-trigger-custom')?.focus();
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
    {#if trigger}
      <button class={`menu-trigger-custom ${triggerClass}`} aria-haspopup="menu" aria-expanded={open} aria-label={label} onclick={() => (open = !open)}>{@render trigger()}</button>
    {:else}
      <button class="button menu-trigger" aria-haspopup="menu" aria-expanded={open} aria-label={label} onclick={() => (open = !open)}>{text}</button>
    {/if}
    {#if open}
      <ul class="menu-list" role="menu" popover="manual" bind:this={list}>
        {#each visible as item, i (`${i}:${item.label}`)}
          {#if item.divider}<li role="separator" class="menu-divider"></li>{/if}
          <li role="none">
            <button
              role="menuitem"
              class="menu-item"
              class:danger={item.danger}
              class:current={item.current}
              class:note-below={item.noteBelow}
              aria-current={item.current ? 'true' : undefined}
              disabled={item.disabled}
              onclick={() => {
                open = false;
                // Focus returns to ⋯, so a dialog opened from here gives it back on close.
                root?.querySelector<HTMLButtonElement>('.menu-trigger, .menu-trigger-custom')?.focus();
                item.onselect();
              }}
              ><span class="menu-label">{item.label}</span>{#if item.note}<span class="menu-note">{item.note}</span>{/if}{#if item.current}<span class="menu-check" aria-hidden="true">✓</span>{/if}</button
            >
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}
