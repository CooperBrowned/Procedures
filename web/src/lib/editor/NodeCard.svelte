<script lang="ts">
  import { tick } from 'svelte';
  import * as Y from 'yjs';
  import Markdown from '../components/Markdown.svelte';
  import Menu, { type MenuItem } from '../components/Menu.svelte';
  import { imageUrl } from '../markdown';
  import { feedback } from '../ui/feedback.svelte';
  import type { Peer } from './connection';
  import { verificationTypeLabel, type VerificationType } from './content';
  import { addImage, addVerification, moveVerificationTo, readVerification, verificationMaps, type OutlineNode } from './doc';
  import { startSort } from './sortable';
  import PastComments from './PastComments.svelte';
  import { usePastComments } from './past-comments.svelte';
  import StepPreview from './StepPreview.svelte';
  import VerificationRow from './VerificationRow.svelte';
  import { useUndoable } from './undo';
  import YTextField from './YTextField.svelte';
  import { imageFiles, insertImages, keepFullRes } from './images';

  let {
    doc,
    node,
    number,
    depth,
    editable,
    version,
    peers,
    procedureId,
    selected,
    expanded,
    menu,
    onselect,
    ontoggle,
    onpresence,
    draggable = true,
    collapsible = true,
    selectable = true,
    panel = false,
    onnudge,
  }: {
    doc: Y.Doc;
    node: OutlineNode;
    number: string;
    depth: 0 | 1;
    editable: boolean;
    version: number;
    peers: Peer[];
    procedureId: string;
    selected: boolean;
    expanded: boolean;
    menu: MenuItem[];
    onselect: (on: boolean) => void;
    ontoggle: () => void;
    onpresence: (nodeId: string | null) => void;
    /** Show the drag handle (off where the step list beside it does the reordering). */
    draggable?: boolean;
    /** Show the expand/collapse toggle (off where the card is the one step on show). */
    collapsible?: boolean;
    /** Show the select checkbox (off where the step list beside it does the selecting). */
    selectable?: boolean;
    /**
     * The one step on show beside the step list (wide screens): no grip, checkbox, toggle or menu
     * (the list does those), Write/Preview on the title's line, and everything lined up under the
     * step's number.
     */
    panel?: boolean;
    /** Move one place up or down: the drag handle's arrow keys. */
    onnudge?: (delta: -1 | 1) => void;
  } = $props();

  async function onHandleKey(e: KeyboardEvent) {
    if (!onnudge || (e.key !== 'ArrowUp' && e.key !== 'ArrowDown')) return;
    e.preventDefault();
    onnudge(e.key === 'ArrowUp' ? -1 : 1);
    await tick();
    document.querySelector<HTMLElement>(`[data-node-id="${node.id}"] [data-drag]`)?.focus();
  }

  const undoable = useUndoable();
  const pastFor = usePastComments();
  const pastComments = $derived(pastFor(node.id));
  let preview = $state(false);
  let uploading = $state<{ done: number; of: number } | null>(null);
  let dropping = $state(false);
  // IMG-02: Keep full resolution, remembered on this device for the next pictures.
  let keepFull = $state(keepFullRes.get());
  $effect(() => keepFullRes.set(keepFull));
  let addType = $state<VerificationType | ''>('');
  let fileInput: HTMLInputElement | undefined = $state();
  let instructionsField: ReturnType<typeof YTextField> | undefined = $state();
  const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
  const key = (k: string) => (mac ? `⌘${k}` : `Ctrl+${k}`);
  // Fixed markup only (no user text), so {@html} is safe here (SEC-03 covers user text).
  const FORMATS: { kind: import('./mdformat').MdFormat; title: string; icon: string }[] = [
    { kind: 'bold', title: `Bold (${key('B')})`, icon: '<b>B</b>' },
    { kind: 'italic', title: `Italic (${key('I')})`, icon: '<i>I</i>' },
    { kind: 'link', title: `Link (${key('K')})`, icon: '🔗' },
    { kind: 'bullets', title: `Bulleted list (${key('Shift+8')})`, icon: '•≡' },
    { kind: 'numbers', title: `Numbered list (${key('Shift+7')})`, icon: '1.' },
    { kind: 'code', title: `Code (${key('E')})`, icon: '<span class="mono">&lt;/&gt;</span>' },
  ];

  const title = $derived(node.map.get('title') as Y.Text);
  const instructions = $derived(node.map.get('instructions') as Y.Text);
  const verifications = $derived.by(() => {
    void version;
    return verificationMaps(node.map).map((v) => readVerification(v.id, v.map));
  });
  const images = $derived.by(() => {
    void version;
    const arr = node.map.get('images');
    return arr instanceof Y.Array ? (arr.toArray() as { sha256: string; alt: string }[]) : [];
  });
  const instructionText = $derived.by(() => {
    void version;
    return instructions?.toString() ?? '';
  });
  const titleText = $derived.by(() => {
    void version;
    return title?.toString() ?? '';
  });
  const editingHere = $derived(peers.filter((p) => p.node === node.id));

  function focus() {
    onpresence(node.id);
  }

  async function addImages(files: File[], at: number | null = null) {
    if (!files.length || uploading || !editable) return;
    uploading = { done: 0, of: files.length };
    await insertImages({
      doc,
      nodeId: node.id,
      procedureId,
      files,
      at,
      fallbackAlt: titleText.trim() || `Step ${number}`,
      onprogress: (done) => (uploading = { done, of: files.length }),
    });
    uploading = null;
    if (fileInput) fileInput.value = '';
  }

  function onPaste(e: ClipboardEvent) {
    const files = imageFiles(e.clipboardData?.files);
    if (!files.length || !editable) return;
    e.preventDefault();
    const t = e.target;
    const inText = t instanceof HTMLTextAreaElement && t.getAttribute('aria-label') === `Step ${number} instructions`;
    addImages(files, inText ? t.selectionStart : null);
  }
  const hasFiles = (e: DragEvent) => !!e.dataTransfer && Array.from(e.dataTransfer.types).includes('Files');
  function onDragOver(e: DragEvent) {
    if (!editable || !hasFiles(e)) return;
    e.preventDefault();
    e.dataTransfer!.dropEffect = 'copy';
    dropping = true;
  }
  function onDragLeave(e: DragEvent) {
    const to = e.relatedTarget as Node | null;
    if (!to || !(e.currentTarget as HTMLElement).contains(to)) dropping = false;
  }
  function onDrop(e: DragEvent) {
    if (!editable || !hasFiles(e)) return;
    e.preventDefault();
    e.stopPropagation();
    dropping = false;
    const files = imageFiles(e.dataTransfer?.files);
    if (files.length) addImages(files);
    else feedback.toast('Only pictures can be added to a step.', 'info');
  }

  function removeImage(sha: string) {
    undoable('Image removed', () => doc.transact(() => {
      const arr = node.map.get('images') as Y.Array<{ sha256: string }>;
      const i = arr.toArray().findIndex((x) => x.sha256 === sha);
      if (i >= 0) arr.delete(i, 1);
      const text = instructions.toString();
      const ref = new RegExp(`\\n?!\\[[^\\]]*\\]\\(${imageUrl(sha).replace(/[.*+?^${}()|[\]\\/]/g, '\\$&')}\\)\\n?`);
      const m = ref.exec(text);
      if (m) instructions.delete(m.index, m[0].length);
    }));
  }

  // ---- Drag verifications to reorder them (same feel as steps) ------------------------------
  let vlist: HTMLUListElement | undefined = $state();

  function onVDown(e: PointerEvent) {
    const handle = (e.target as HTMLElement).closest<HTMLElement>('[data-vdrag]');
    if (!handle || !editable || !vlist || e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    const id = handle.dataset.vdrag!;
    startSort({ event: e, handle, container: vlist, group: `v:${node.id}`, id, ondrop: (t) => moveVerificationTo(doc, node.id, id, t.index) });
  }

  async function add(type: VerificationType) {
    const vid = addVerification(doc, node.id, type);
    addType = '';
    // Straight to naming it.
    await tick();
    if (vid) document.querySelector<HTMLInputElement>(`[data-vid="${vid}"] .vrow-label`)?.focus();
  }
</script>

{#snippet modeSwitch()}
  <!-- Write shows the step's parts for editing; Preview shows the whole step as a runner sees it. -->
  <div class="seg step-mode" role="group" aria-label={`Step ${number} view`}>
    <button class="seg-btn" aria-pressed={!preview} onclick={() => (preview = false)}>{editable ? 'Write' : 'Details'}</button>
    <button class="seg-btn" aria-pressed={preview} onclick={() => (preview = true)}>Preview</button>
  </div>
{/snippet}

<article class="node-card" class:substep={depth === 1 && !panel} class:panel class:is-selected={selected} data-node-id={node.id} data-depth={depth}>
  <div class="node-head">
    {#if editable && !panel}
      {#if draggable}
        <button class="drag-handle" data-drag={node.id} aria-label={`Reorder ${number}: drag, or use the up and down arrow keys`} title="Drag to reorder" onkeydown={onHandleKey}>⠿</button>
      {/if}
      {#if selectable}
        <input type="checkbox" class="node-select" checked={selected} onchange={(e) => onselect((e.currentTarget as HTMLInputElement).checked)} aria-label={`Select step ${number}`} />
      {/if}
    {/if}
    <span class="num">{number}</span>
    {#if title}
      <YTextField text={title} wrap label={`Step ${number} title`} placeholder={depth === 0 ? 'Step title' : 'Substep title'} maxlength={200} readonly={!editable} class="node-title" onfocus={focus} onblur={() => onpresence(null)} />
    {/if}
    {#if !expanded && pastComments.length}
      {@const k = pastComments.length}
      <span class="past-count" role="img" aria-label={`${k} comment${k === 1 ? '' : 's'} from past runs`} title={`${k} comment${k === 1 ? '' : 's'} from past runs`}
        ><svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true"
          ><path d="M3 3h10a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H7l-3 2.5V11H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" /></svg
        >{k}</span
      >
    {/if}
    {#each editingHere as p (p.key)}
      <span class="peer-dot" style={`--peer:${p.color}`} title={`${p.name} is editing this`} role="img" aria-label={`${p.name} is editing this`}>{p.name.slice(0, 1)}</span>
    {/each}
    {#if panel}
      {@render modeSwitch()}
    {:else if collapsible}
      <button class="button icon" aria-expanded={expanded} aria-label={expanded ? `Collapse ${number}` : `Expand ${number}`} onclick={ontoggle}>{expanded ? '▾' : '▸'}</button>
    {/if}
    <Menu items={menu} label={`Actions for ${number}`} />
  </div>

  {#if expanded}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="node-body stack" class:drop-target={dropping} data-drop-label={`Drop to add to step ${number}`} onpaste={onPaste} ondragover={onDragOver} ondragleave={onDragLeave} ondrop={onDrop}>
      {#if !panel}{@render modeSwitch()}{/if}
      <!-- First, so the step can be fixed with what runners said in mind. One line until opened. -->
      {#if pastComments.length}<PastComments comments={pastComments} nodeId={node.id} {number} />{/if}
      {#if preview}
        <StepPreview {number} title={titleText} instructions={instructionText} {images} {verifications} />
      {:else}
      <span class="small muted">Instructions</span>
      {#if !editable}
        {#if instructionText.trim()}<Markdown source={instructionText} />{:else}<p class="muted small">No instructions.</p>{/if}
      {:else if instructions}
        <div class="md-toolbar" role="toolbar" aria-label={`Formatting for step ${number}`}>
          {#each FORMATS as f (f.kind)}
            <button
              type="button"
              class="md-btn"
              title={f.title}
              onmousedown={(e) => e.preventDefault()}
              onclick={() => instructionsField?.format(f.kind)}><span aria-hidden="true">{@html f.icon}</span><span class="sr-only">{f.title}</span></button
            >
          {/each}
        </div>
        <YTextField
          bind:this={instructionsField}
          markdown
          text={instructions}
          multiline
          rows={3}
          label={`Step ${number} instructions`}
          placeholder="Instructions in Markdown: **bold**, lists, tables, links…"
          maxlength={50000}
          onfocus={focus}
          onblur={() => onpresence(null)}
        />
      {/if}

      {#if images.length || editable}
        <div class="images-strip">
          {#each images as img (img.sha256)}
            <figure class="thumb">
              <img src={imageUrl(img.sha256)} alt={img.alt} loading="lazy" />
              {#if editable}<button class="thumb-remove" aria-label={`Remove image ${img.alt}`} onclick={() => removeImage(img.sha256)}>✕</button>{/if}
            </figure>
          {/each}
          {#if editable}
            <label class="button add-image" class:busy={uploading}>
              {uploading ? (uploading.of > 1 ? `Uploading ${uploading.done + 1} of ${uploading.of}…` : 'Uploading…') : '+ Image'}
              <input bind:this={fileInput} type="file" accept="image/*" multiple class="sr-only" aria-label={`Add images to step ${number}`} disabled={!!uploading} onchange={(e) => addImages(imageFiles((e.currentTarget as HTMLInputElement).files))} />
            </label>
          {/if}
        </div>
        {#if editable}
          <div class="image-hints">
            {#if !images.length}<span>or paste or drop pictures anywhere in this step</span>{/if}
            <label class="check-inline"><input type="checkbox" bind:checked={keepFull} /> Keep full resolution</label>
          </div>
        {/if}
      {/if}

      <div class="stack-tight">
        <span class="small muted">Verifications</span>
        {#if verifications.length}
          <ul class="vrows" bind:this={vlist} onpointerdown={onVDown}>
            {#each verifications as v, i (v.id)}
              <VerificationRow {doc} nodeId={node.id} {v} {editable} first={i === 0} last={i === verifications.length - 1} {number} index={i} />
            {/each}
          </ul>
        {:else}
          <p class="muted small">None. This step is completed with a single Complete.</p>
        {/if}
        {#if editable}
          <label class="add-verification">
            <span class="sr-only">Add a verification</span>
            <select bind:value={addType} onchange={() => addType && add(addType)}>
              <option value="">+ Add verification…</option>
              {#each Object.entries(verificationTypeLabel) as [value, label] (value)}<option {value}>{label}</option>{/each}
            </select>
          </label>
        {/if}
      </div>
      {/if}
    </div>
  {/if}
</article>
