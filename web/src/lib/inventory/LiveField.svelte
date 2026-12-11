<script lang="ts">
  import { onDestroy } from 'svelte';
  import type { InventoryLive } from './live.svelte';

  // PART-22: one person edits a field at a time. Focusing takes the field's lease, others see
  // the text as it's typed, and the value is saved on blur, after 2 s idle, and at least every
  // 10 s (as RT-04/05 for runs).
  let {
    live,
    partId,
    field,
    label,
    value,
    editable,
    multiline = false,
    inputmode,
    placeholder = '',
    maxlength = 200,
    help,
    onsave,
  }: {
    live: InventoryLive;
    partId: string;
    /** Lease key: the field name, plus the revision for revision fields. */
    field: string;
    label: string;
    value: string;
    editable: boolean;
    multiline?: boolean;
    inputmode?: 'decimal' | 'numeric' | 'text';
    placeholder?: string;
    maxlength?: number;
    help?: string;
    onsave: (v: string) => Promise<void>;
  } = $props();

  let draft = $state<string | null>(null);
  let holding = false;
  let error = $state('');
  let idle: ReturnType<typeof setTimeout> | null = null;
  let max: ReturnType<typeof setTimeout> | null = null;
  let typingTimer: ReturnType<typeof setTimeout> | null = null;
  let heartbeat: ReturnType<typeof setInterval> | null = null;

  const lockedBy = $derived(live.heldByOther(field));
  const theirs = $derived(lockedBy ? live.typing[field]?.text : undefined);
  const shown = $derived(draft ?? theirs ?? value);

  function clear() {
    for (const t of [idle, max, typingTimer]) if (t) clearTimeout(t);
    if (heartbeat) clearInterval(heartbeat);
    idle = max = typingTimer = heartbeat = null;
  }

  async function commit() {
    if (idle) clearTimeout(idle);
    if (max) clearTimeout(max);
    idle = max = null;
    if (draft === null || draft === value) return;
    const v = draft;
    try {
      await onsave(v);
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function focus() {
    if (lockedBy || !editable) return;
    live.lease(partId, field);
    holding = true;
    draft = value;
    heartbeat = setInterval(() => live.lease(partId, field), 10_000);
  }

  function input(e: Event) {
    draft = (e.currentTarget as HTMLInputElement | HTMLTextAreaElement).value;
    typingTimer ??= setTimeout(() => {
      typingTimer = null;
      if (draft !== null) live.sendTyping(partId, field, draft);
    }, 150);
    if (idle) clearTimeout(idle);
    idle = setTimeout(commit, 2_000);
    max ??= setTimeout(commit, 10_000);
  }

  async function blur() {
    await commit();
    clear();
    if (holding) live.release(partId, field);
    holding = false;
    if (!error) draft = null;
  }

  onDestroy(() => {
    if (draft !== null && draft !== value) onsave(draft).catch(() => {});
    clear();
    if (holding) live.release(partId, field);
  });
</script>

<label class="live-field">
  <span class="field-head">
    <span>{label}</span>
    {#if lockedBy}<span class="small lease-note" aria-live="polite">✎ {lockedBy.name} is editing…</span>{/if}
  </span>
  {#if multiline}
    <textarea rows="5" value={shown} readonly={!editable || !!lockedBy} {maxlength} {placeholder} onfocus={focus} oninput={input} onblur={blur}></textarea>
  {:else}
    <input value={shown} readonly={!editable || !!lockedBy} {maxlength} {placeholder} {inputmode} onfocus={focus} oninput={input} onblur={blur} />
  {/if}
  {#if help}<span class="small muted">{help}</span>{/if}
  {#if error}<span class="field-error" role="alert">{error}</span>{/if}
</label>
