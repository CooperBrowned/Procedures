<script lang="ts">
  import { tick } from 'svelte';
  import * as Y from 'yjs';
  import Markdown from '../components/Markdown.svelte';
  import Menu, { type MenuItem } from '../components/Menu.svelte';
  import { uploadImage } from '../images/upload';
  import { imageUrl } from '../markdown';
  import { feedback, toast } from '../ui/feedback.svelte';
  import type { Peer } from './connection';
  import { verificationTypeLabel, type VerificationType } from './content';
  import { addImage, addVerification, readVerification, verificationMaps, type OutlineNode } from './doc';
  import VerificationRow from './VerificationRow.svelte';
  import { useUndoable } from './undo';
  import YTextField from './YTextField.svelte';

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
  } = $props();

  const undoable = useUndoable();
  let preview = $state(false);
  let uploading = $state(false);
  let addType = $state<VerificationType | ''>('');
  let fileInput: HTMLInputElement | undefined = $state();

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
  const editingHere = $derived(peers.filter((p) => p.node === node.id));

  function focus() {
    onpresence(node.id);
  }

  async function addImages(files: FileList | null) {
    if (!files?.length) return;
    uploading = true;
    for (const file of Array.from(files)) {
      const done = await feedback.attempt(async () => {
        const { attachment } = await uploadImage(procedureId, file, false);
        const alt = file.name.replace(/\.[^.]+$/, '');
        addImage(doc, node.id, { sha256: attachment.sha256, alt });
        // EDIT-07: referenced from the Markdown, where it renders and opens full screen.
        doc.transact(() => {
          const sep = instructions.length && !instructions.toString().endsWith('\n') ? '\n\n' : '';
          instructions.insert(instructions.length, `${sep}![${alt}](${imageUrl(attachment.sha256)})\n`);
        });
      });
      if (!done) break;
    }
    uploading = false;
    if (fileInput) fileInput.value = '';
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

  async function add(type: VerificationType) {
    const vid = addVerification(doc, node.id, type);
    addType = '';
    toast(`${verificationTypeLabel[type]} verification added`);
    // Straight to naming it.
    await tick();
    if (vid) document.querySelector<HTMLInputElement>(`[data-vid="${vid}"] .vrow-label`)?.focus();
  }
</script>

<article class="node-card" class:substep={depth === 1} class:is-selected={selected} data-node-id={node.id} data-depth={depth}>
  <div class="node-head">
    {#if editable}
      <button class="drag-handle" data-drag={node.id} aria-label={`Drag ${number} to reorder`} title="Drag to reorder">⠿</button>
      <input type="checkbox" class="node-select" checked={selected} onchange={(e) => onselect((e.currentTarget as HTMLInputElement).checked)} aria-label={`Select step ${number}`} />
    {/if}
    <span class="num">{number}</span>
    {#if title}
      <YTextField text={title} label={`Step ${number} title`} placeholder={depth === 0 ? 'Step title' : 'Substep title'} maxlength={200} readonly={!editable} class="node-title" onfocus={focus} onblur={() => onpresence(null)} />
    {/if}
    {#each editingHere as p (p.key)}
      <span class="peer-dot" style={`--peer:${p.color}`} title={`${p.name} is editing this`} role="img" aria-label={`${p.name} is editing this`}>{p.name.slice(0, 1)}</span>
    {/each}
    <button class="button icon" aria-expanded={expanded} aria-label={expanded ? `Collapse ${number}` : `Expand ${number}`} onclick={ontoggle}>{expanded ? '▾' : '▸'}</button>
    <Menu items={menu} label={`Actions for ${number}`} />
  </div>

  {#if expanded}
    <div class="node-body stack">
      <div class="field-head">
        <span class="small muted">Instructions</span>
        <div class="seg" role="group" aria-label="Instructions view">
          <button class="seg-btn" aria-pressed={!preview} onclick={() => (preview = false)}>Write</button>
          <button class="seg-btn" aria-pressed={preview} onclick={() => (preview = true)}>Preview</button>
        </div>
      </div>
      {#if preview || !editable}
        {#if instructionText.trim()}<Markdown source={instructionText} />{:else}<p class="muted small">No instructions.</p>{/if}
      {:else if instructions}
        <YTextField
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
              {uploading ? 'Uploading…' : '+ Image'}
              <input bind:this={fileInput} type="file" accept="image/*" multiple class="sr-only" aria-label={`Add images to step ${number}`} disabled={uploading} onchange={(e) => addImages((e.currentTarget as HTMLInputElement).files)} />
            </label>
          {/if}
        </div>
      {/if}

      <div class="stack-tight">
        <span class="small muted">Verifications</span>
        {#if verifications.length}
          <ul class="vrows">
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
    </div>
  {/if}
</article>
