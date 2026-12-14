<script lang="ts">
  import { inventory, partCode, type Kind, type PartSummary } from './api';

  // Find a part by name, any IPN, bare number or MPN (UI-07) and pick it. Void and obsolete
  // parts aren't offered (PART-19/20).
  let {
    workspaceId,
    label = 'Add a part',
    exclude = [],
    kind,
    initial = '',
    onpick,
  }: { workspaceId: string; label?: string; exclude?: string[]; kind?: Kind; initial?: string; onpick: (p: PartSummary) => void } = $props();

  // svelte-ignore state_referenced_locally
  let q = $state(initial);
  let results = $state<PartSummary[]>([]);
  let open = $state(false);
  let active = $state(0);
  // Enter pressed before the results came back picks the first one when they do.
  let pendingEnter = false;
  const id = $props.id();

  $effect(() => {
    const text = q.trim();
    if (!text) {
      results = [];
      return;
    }
    const t = setTimeout(async () => {
      try {
        const r = await inventory(workspaceId).parts({ q: text, kind });
        results = r.filter((p) => !exclude.includes(p.id)).slice(0, 12);
        active = 0;
        open = true;
        if (pendingEnter && results[0]) pick(results[0]);
        pendingEnter = false;
      } catch {
        results = [];
      }
    }, 150);
    return () => clearTimeout(t);
  });

  function pick(p: PartSummary) {
    onpick(p);
    q = '';
    results = [];
    open = false;
  }

  function key(e: KeyboardEvent) {
    if (!results.length) {
      if (e.key === 'Enter' && q.trim()) (e.preventDefault(), (pendingEnter = true));
      return;
    }
    if (e.key === 'ArrowDown') (e.preventDefault(), (active = (active + 1) % results.length));
    else if (e.key === 'ArrowUp') (e.preventDefault(), (active = (active - 1 + results.length) % results.length));
    else if (e.key === 'Enter') (e.preventDefault(), pick(results[active]!));
    else if (e.key === 'Escape') open = false;
  }
</script>

<div class="part-picker">
  <input
    type="search"
    aria-label={label}
    placeholder={`${label}: name, part number, MPN…`}
    role="combobox"
    aria-expanded={open && results.length > 0}
    aria-controls={`${id}-list`}
    aria-activedescendant={open && results.length ? `${id}-${active}` : undefined}
    autocomplete="off"
    bind:value={q}
    onkeydown={key}
    oninput={() => (pendingEnter = false)}
    onfocus={() => (open = true)}
    onblur={() => setTimeout(() => (open = false), 150)}
  />
  {#if open && results.length}
    <ul class="picker-list card" id={`${id}-list`} role="listbox" aria-label="Matching parts">
      {#each results as p, i (p.id)}
        <li id={`${id}-${i}`} role="option" aria-selected={i === active}>
          <button type="button" class="picker-item" class:active={i === active} onmousedown={(e) => e.preventDefault()} onclick={() => pick(p)}>
            <span class="mono small">{partCode(p)}</span> <span>{p.name}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>
