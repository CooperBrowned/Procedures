<script lang="ts">
  import * as Y from 'yjs';
  import { LOCAL_TEXT } from './undo';
  import { applyFormat, continueList, shortcut, type Edit, type MdFormat } from './mdformat';

  // An <input> or <textarea> bound to a shared Y.Text (EDIT-13): local typing becomes minimal
  // CRDT edits; remote edits update the field while keeping the caret where the user left it.
  let {
    text,
    multiline = false,
    wrap = false,
    readonly = false,
    label,
    placeholder = '',
    maxlength,
    rows = 3,
    markdown = false,
    class: className = '',
    onfocus,
    onblur,
  }: {
    text: Y.Text;
    multiline?: boolean;
    /** One line of text that wraps instead of scrolling sideways (titles on phones). */
    wrap?: boolean;
    readonly?: boolean;
    label: string;
    placeholder?: string;
    maxlength?: number;
    rows?: number;
    /** Markdown shortcuts (Ctrl+B, Ctrl+I, Ctrl+K…) and list continuation on Enter. */
    markdown?: boolean;
    class?: string;
    onfocus?: () => void;
    onblur?: () => void;
  } = $props();

  // Shared with the undo manager, so typing can be undone (and this field skips its own echo).
  const ORIGIN = LOCAL_TEXT;
  let el: HTMLInputElement | HTMLTextAreaElement | undefined = $state();
  let value = $state('');

  function autosize() {
    if (el instanceof HTMLTextAreaElement) {
      el.style.height = 'auto';
      el.style.height = `${el.scrollHeight + 2}px`;
    }
  }

  function onInput() {
    if (!el) return;
    if (wrap && /[\r\n]/.test(el.value)) el.value = el.value.replace(/[\r\n]+/g, ' ');
    const next = el.value;
    const prev = text.toString();
    if (next === prev) return;
    let start = 0;
    while (start < prev.length && start < next.length && prev[start] === next[start]) start++;
    let endPrev = prev.length;
    let endNext = next.length;
    while (endPrev > start && endNext > start && prev[endPrev - 1] === next[endNext - 1]) {
      endPrev--;
      endNext--;
    }
    text.doc?.transact(() => {
      if (endPrev > start) text.delete(start, endPrev - start);
      if (endNext > start) text.insert(start, next.slice(start, endNext));
    }, ORIGIN);
    value = next;
    autosize();
  }

  function observer(event: Y.YTextEvent) {
    if (event.transaction.origin === ORIGIN) return;
    const field = el;
    const focused = field && document.activeElement === field;
    let selStart = field?.selectionStart ?? 0;
    let selEnd = field?.selectionEnd ?? 0;
    let index = 0;
    for (const op of event.delta) {
      if (op.retain) index += op.retain;
      else if (typeof op.insert === 'string') {
        const n = op.insert.length;
        if (index <= selStart) selStart += n;
        if (index < selEnd) selEnd += n;
        index += n;
      } else if (op.delete) {
        const n = op.delete;
        if (index < selStart) selStart -= Math.min(n, selStart - index);
        if (index < selEnd) selEnd -= Math.min(n, selEnd - index);
      }
    }
    value = text.toString();
    if (field) {
      field.value = value;
      if (focused) field.setSelectionRange(selStart, selEnd);
      autosize();
    }
  }

  function apply(edit: Edit) {
    if (!el) return;
    el.value = edit.text;
    onInput();
    el.setSelectionRange(edit.start, edit.end);
  }

  /** Format the selection (toolbar buttons call this). */
  export function format(f: MdFormat) {
    if (!el || readonly) return;
    el.focus();
    apply(applyFormat(el.value, el.selectionStart ?? 0, el.selectionEnd ?? 0, f));
  }

  function onMarkdownKey(e: KeyboardEvent) {
    if (!el || readonly || e.isComposing) return;
    const f = shortcut(e);
    if (f) {
      e.preventDefault();
      e.stopPropagation();
      format(f);
      return;
    }
    if (e.key === 'Enter' && !e.shiftKey && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const edit = continueList(el.value, el.selectionStart ?? 0, el.selectionEnd ?? 0);
      if (edit) {
        e.preventDefault();
        apply(edit);
      }
    }
  }

  $effect(() => {
    const t = text;
    value = t.toString();
    t.observe(observer);
    return () => t.unobserve(observer);
  });

  $effect(() => {
    void value;
    autosize();
  });

  // Re-fit when the field's width changes (rotating a phone, the layout reflowing).
  $effect(() => {
    if (!(el instanceof HTMLTextAreaElement)) return;
    let width = 0;
    const ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect.width ?? 0;
      if (w !== width) {
        width = w;
        autosize();
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

</script>

{#if wrap}
  <textarea
    bind:this={el}
    class="{className} wrap-line"
    {value}
    {readonly}
    {placeholder}
    {maxlength}
    rows="1"
    aria-label={label}
    oninput={onInput}
    onkeydown={(e) => e.key === 'Enter' && e.preventDefault()}
    {onfocus}
    {onblur}
  ></textarea>
{:else if multiline}
  <textarea
    bind:this={el}
    class={className}
    {value}
    {readonly}
    {placeholder}
    {maxlength}
    {rows}
    aria-label={label}
    oninput={onInput}
    onkeydown={markdown ? onMarkdownKey : undefined}
    {onfocus}
    {onblur}
  ></textarea>
{:else}
  <input bind:this={el} class={className} {value} {readonly} {placeholder} {maxlength} aria-label={label} oninput={onInput} {onfocus} {onblur} />
{/if}
