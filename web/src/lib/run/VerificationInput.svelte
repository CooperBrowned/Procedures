<script lang="ts">
  import { onDestroy } from 'svelte';
  import ImageViewer from '../components/ImageViewer.svelte';
  import { DECIMAL, rangeState } from '../decimal';
  import { checkName, specText, type VerificationDef } from '../editor/content';
  import { uploadImage } from '../images/upload';
  import { imageUrl } from '../markdown';
  import { confirmAction, feedback } from '../ui/feedback.svelte';
  import type { MakePlan, VerificationState } from './api';
  import PartCheck from './PartCheck.svelte';
  import type { RunConnection } from './connection.svelte';
  import { runPrefs } from './prefs.svelte';

  let {
    conn,
    nodeId,
    def,
    vs,
    disabled,
    procedureId,
    plan = null,
  }: {
    conn: RunConnection;
    nodeId: string;
    def: VerificationDef;
    vs: VerificationState | undefined;
    disabled: boolean;
    procedureId: string;
    plan?: MakePlan | null;
  } = $props();

  const vid = $derived(def.id);
  const label = $derived(checkName(def));
  const required = $derived(!def.optional);

  // ---- Number (RUN-16): exact decimal check as you type; out of range warns but never blocks.
  let numberDraft = $state<string | null>(null);
  const numberValue = $derived(numberDraft ?? vs?.number ?? '');
  const range = $derived(rangeState(def.kind, numberValue));
  const numberInvalid = $derived(numberValue.trim() !== '' && !DECIMAL.test(numberValue.trim()));

  function setDraft(v: string | null) {
    const { [vid]: _old, ...rest } = conn.drafts;
    conn.drafts = v === null ? rest : { ...rest, [vid]: v };
  }

  // Keep showing (and counting) the typed value until the server has it: clearing it first made
  // the field flash empty while saving. One send at a time, so blur + Complete don't send twice.
  let numberSending: Promise<void> | null = null;

  function commitNumber(): Promise<void> {
    if (numberSending) return numberSending.then(() => commitNumber());
    if (numberDraft === null) return Promise.resolve();
    const sent = numberDraft;
    const v = sent.trim();
    if (v !== '' && !DECIMAL.test(v)) return Promise.resolve();
    const value = v === '' ? null : v;
    numberSending = (async () => {
      try {
        if (value !== (vs?.number ?? null)) await conn.submit({ type: 'verify.number_set', payload: { node_id: nodeId, verification_id: vid, value } });
      } finally {
        numberSending = null;
        // Typed again meanwhile? Keep the newer text.
        if (numberDraft === sent) {
          numberDraft = null;
          setDraft(null);
        }
      }
    })();
    return numberSending;
  }

  function onNumberInput(v: string) {
    numberDraft = v;
    setDraft(DECIMAL.test(v.trim()) ? v.trim() : null);
  }

  /** iOS decimal keyboards have no minus key. */
  function flipSign() {
    const v = numberValue.trim();
    onNumberInput(v.startsWith('-') ? v.slice(1) : `-${v.replace(/^\+/, '')}`);
  }
  const allowsNegative = $derived(def.kind.type === 'number' && (def.kind.min === null || def.kind.min.startsWith('-')));
  const placeholder = $derived(def.kind.type === 'number' && def.kind.decimals ? `0.${'0'.repeat(def.kind.decimals)}` : '');

  // ---- Text (RT-04/05): exclusive lease while focused, live typing to others, commits on
  // blur, after 2 s idle and at least every 10 s.
  let textDraft = $state<string | null>(null);
  let holding = $state(false);
  let idleTimer: ReturnType<typeof setTimeout> | null = null;
  let maxTimer: ReturnType<typeof setTimeout> | null = null;
  let heartbeat: ReturnType<typeof setInterval> | null = null;
  let typingTimer: ReturnType<typeof setTimeout> | null = null;
  const lockedBy = $derived(def.kind.type === 'text' ? conn.heldByOther(vid) : undefined);
  const liveText = $derived(lockedBy ? conn.typing[vid]?.text : undefined);
  const textValue = $derived(textDraft ?? liveText ?? vs?.text ?? '');

  function clearTimers() {
    for (const t of [idleTimer, maxTimer, typingTimer]) if (t) clearTimeout(t);
    if (heartbeat) clearInterval(heartbeat);
    idleTimer = maxTimer = typingTimer = heartbeat = null;
  }

  async function commitText() {
    if (idleTimer) clearTimeout(idleTimer);
    if (maxTimer) clearTimeout(maxTimer);
    idleTimer = maxTimer = null;
    if (textDraft === null) return;
    const text = textDraft;
    if (text !== (vs?.text ?? '')) await conn.submit({ type: 'verify.text_committed', payload: { node_id: nodeId, verification_id: vid, text } });
    if (textDraft === text || textDraft === null) setDraft(null);
  }

  function onTextFocus() {
    if (lockedBy) return;
    conn.lease(vid);
    holding = true;
    textDraft = vs?.text ?? '';
    heartbeat = setInterval(() => conn.lease(vid), 10_000);
  }

  function onTextInput(e: Event) {
    textDraft = (e.currentTarget as HTMLTextAreaElement).value;
    setDraft(textDraft.trim() ? textDraft : null);
    if (!typingTimer) {
      typingTimer = setTimeout(() => {
        typingTimer = null;
        if (textDraft !== null) conn.sendTyping(vid, textDraft);
      }, 150);
    }
    if (idleTimer) clearTimeout(idleTimer);
    idleTimer = setTimeout(commitText, 2_000);
    maxTimer ??= setTimeout(commitText, 10_000);
  }

  async function onTextBlur() {
    await commitText();
    clearTimers();
    if (holding) conn.release(vid);
    holding = false;
    textDraft = null;
  }

  // Completing the step sends whatever is typed here first.
  // svelte-ignore state_referenced_locally
  const unregister = conn.registerFlush(async () => {
    await commitNumber();
    await commitText();
  });

  onDestroy(() => {
    unregister();
    setDraft(null);
    if (textDraft !== null && textDraft !== (vs?.text ?? '')) {
      // RT-07: don't lose what was typed when the view closes mid-edit.
      conn.submit({ type: 'verify.text_committed', payload: { node_id: nodeId, verification_id: vid, text: textDraft } });
    }
    clearTimers();
    if (holding) conn.release(vid);
  });

  // ---- Images (RUN-18/19): add from files or the camera; no prompt between shots.
  let uploading = $state(0);
  let viewing = $state<{ src: string; alt: string } | null>(null);
  let viewingId = $state<string | null>(null);
  let meta = $state<Record<string, unknown> | null>(null);

  async function addFiles(files: FileList | null, input: HTMLInputElement) {
    const list = Array.from(files ?? []);
    input.value = '';
    for (const file of list) {
      uploading++;
      await feedback.attempt(async () => {
        const { attachment } = await uploadImage(procedureId, file, runPrefs.keepFull);
        await conn.submit({ type: 'verify.image_added', payload: { node_id: nodeId, verification_id: vid, image: attachment } });
      });
      uploading--;
    }
  }

  async function open(a: { id: string; image: { sha256: string } }) {
    viewing = { src: imageUrl(a.image.sha256), alt: label };
    viewingId = a.id;
    meta = null;
    const res = await fetch(`/api/images/${a.image.sha256}/metadata`, { credentials: 'same-origin' }).then((r) => (r.ok ? r.json() : null));
    try {
      meta = res?.metadata_json ? JSON.parse(res.metadata_json) : {};
    } catch {
      meta = {};
    }
  }

  async function removeImage() {
    if (!viewingId) return;
    const ok = await confirmAction({ title: 'Remove this photo?', message: 'It stays in the run history.', confirmLabel: 'Remove', danger: true });
    if (!ok) return;
    await conn.submit({ type: 'verify.image_removed', payload: { node_id: nodeId, verification_id: vid, attachment_id: viewingId } });
    viewing = null;
  }

  const isPhone = typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches;
</script>

<div class="vinput" class:required>
  {#if def.kind.type === 'checkbox'}
    <button
      class="check-row"
      role="checkbox"
      aria-checked={!!vs?.checked}
      aria-required={required}
      {disabled}
      onclick={() => conn.submit({ type: 'verify.checkbox_set', payload: { node_id: nodeId, verification_id: vid, checked: !vs?.checked } })}
    >
      <span class="check-box" aria-hidden="true">{vs?.checked ? '✓' : ''}</span>
      <span class="grow">{label}</span>
      {#if def.optional}<span class="tag tag-muted">Optional</span>{/if}
    </button>
  {:else if def.kind.type === 'number'}
    <label class="stack-tight">
      <span class="vlabel">{label}{#if def.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
      <span class="row">
        <input
          class="number-input"
          aria-required={required}
          {placeholder}
          class:invalid={numberInvalid}
          class:out={range === 'out'}
          class:in={range === 'in'}
          inputmode="decimal"
          autocomplete="off"
          value={numberValue}
          {disabled}
          oninput={(e) => onNumberInput((e.currentTarget as HTMLInputElement).value)}
          onblur={commitNumber}
          onkeydown={(e) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur()}
        />
        {#if def.kind.unit}<span class="muted">{def.kind.unit}</span>{/if}
        {#if allowsNegative && !disabled}<button type="button" class="button sign-btn" aria-label="Change sign (plus or minus)" onclick={flipSign}>±</button>{/if}
      </span>
      <span class="small" aria-live="polite">
        {#if numberInvalid}<span class="field-error">Numbers only, like 1.25</span>
        {:else if range === 'out'}<span class="range-out">Out of range{disabled ? '.' : '. It will be flagged as an issue, but you can still complete the step.'}</span>
          <span class="muted">{specText(def.kind)}</span>
        {:else if range === 'in'}<span class="range-in">In range.</span> <span class="muted">{specText(def.kind)}</span>
        {:else if specText(def.kind)}<span class="muted">{specText(def.kind)}</span>{/if}
      </span>
    </label>
  {:else if def.kind.type === 'part'}
    <PartCheck {conn} {nodeId} {def} {vs} {disabled} {plan} />
  {:else if def.kind.type === 'text'}
    <label class="stack-tight">
      <span class="vlabel">{label}{#if def.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
      <textarea
        aria-required={required}
        rows="2"
        maxlength="10000"
        value={textValue}
        disabled={disabled}
        readonly={!!lockedBy}
        onfocus={onTextFocus}
        oninput={onTextInput}
        onblur={onTextBlur}
      ></textarea>
      {#if lockedBy}<span class="small lease-note" aria-live="polite">✎ {lockedBy.name} is editing this…</span>{/if}
    </label>
  {:else}
    <div class="stack-tight">
      <span class="vlabel">{label}{#if def.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
      <div class="images-strip">
        {#each vs?.images ?? [] as a, i (a.id)}
          <button class="thumb" onclick={() => open(a)} aria-label={`Open photo ${i + 1} of ${vs?.images.length} for ${label}`}>
            <img src={imageUrl(a.image.thumb_sha256)} alt="" loading="lazy" />
          </button>
        {/each}
        {#if uploading}<span class="thumb thumb-busy" role="status">Uploading {uploading}…</span>{/if}
      </div>
      {#if !disabled}
        <div class="row wrap">
          {#if isPhone}
            <label class="button primary">
              📷 Take photo
              <input type="file" accept="image/*" capture="environment" class="sr-only" aria-label={`Take a photo for ${label}`} onchange={(e) => addFiles((e.currentTarget as HTMLInputElement).files, e.currentTarget as HTMLInputElement)} />
            </label>
          {/if}
          <label class="button">
            Add photos
            <input type="file" accept="image/*" multiple class="sr-only" aria-label={`Add photos for ${label}`} onchange={(e) => addFiles((e.currentTarget as HTMLInputElement).files, e.currentTarget as HTMLInputElement)} />
          </label>
          <label class="row small" title="Also keeps the original file. Remembered on this device.">
            <input type="checkbox" checked={runPrefs.keepFull} onchange={(e) => runPrefs.setKeepFull((e.currentTarget as HTMLInputElement).checked)} /> Keep full resolution
          </label>
        </div>
      {/if}
    </div>
  {/if}
</div>

<ImageViewer bind:image={viewing}>
  {#snippet details()}
    {#if meta}
      <dl class="meta-list small">
        {#if meta.taken}<dt>Taken</dt><dd>{meta.taken}{meta.offset ? ` (UTC${meta.offset})` : ''}</dd>{/if}
        {#if meta.make || meta.model}<dt>Camera</dt><dd>{[meta.make, meta.model].filter(Boolean).join(' ')}</dd>{/if}
        {#if meta.gps}
          {@const g = meta.gps as { lat: number; lon: number }}
          <dt>Location</dt>
          <dd><a href={`https://www.openstreetmap.org/?mlat=${g.lat}&mlon=${g.lon}#map=17/${g.lat}/${g.lon}`} target="_blank" rel="noopener noreferrer">{g.lat.toFixed(5)}, {g.lon.toFixed(5)}</a></dd>
        {/if}
      </dl>
    {/if}
    {#if !disabled}<button class="button danger" onclick={removeImage}>Remove photo</button>{/if}
  {/snippet}
</ImageViewer>
