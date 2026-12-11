<script lang="ts">
  import { onDestroy } from 'svelte';
  import ImageViewer from '../components/ImageViewer.svelte';
  import Markdown from '../components/Markdown.svelte';
  import { DECIMAL, rangeState } from '../decimal';
  import { imageUrl } from '../markdown';
  import { checkName, specText, type VerificationDef } from './content';

  // Try a step the way someone running it will see it: instructions, images and working
  // verifications. Nothing is saved, and it starts fresh each time. The definitions are live: if
  // someone edits the step meanwhile, their change shows here at once (the editor always wins),
  // values tried for unchanged verifications stay, and new verifications simply appear.
  let {
    number,
    title,
    instructions,
    images,
    verifications,
  }: { number: string; title: string; instructions: string; images: { sha256: string; alt: string }[]; verifications: VerificationDef[] } = $props();

  interface Tried {
    type: string;
    checked: boolean;
    number: string;
    text: string;
    photos: string[];
  }

  let tried = $state<Record<string, Tried>>({});
  let completed = $state(false);
  let viewing = $state<{ src: string; alt: string } | null>(null);
  const isPhone = typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches;

  /** What was tried for `v`; a verification whose type changed starts over. */
  function get(v: VerificationDef): Tried {
    const t = tried[v.id];
    return t && t.type === v.kind.type ? t : { type: v.kind.type, checked: false, number: '', text: '', photos: [] };
  }

  function update(v: VerificationDef, change: Partial<Tried>) {
    tried = { ...tried, [v.id]: { ...get(v), ...change } };
    completed = false;
  }

  function addPhotos(v: VerificationDef, input: HTMLInputElement) {
    const urls = Array.from(input.files ?? []).map((f) => URL.createObjectURL(f));
    input.value = '';
    update(v, { photos: [...get(v).photos, ...urls] });
  }

  function removePhoto(v: VerificationDef, url: string) {
    URL.revokeObjectURL(url);
    update(v, { photos: get(v).photos.filter((p) => p !== url) });
  }

  onDestroy(() => {
    for (const t of Object.values(tried)) for (const url of t.photos) URL.revokeObjectURL(url);
  });

  // The same rule as the run page (RUN-11).
  const satisfied = (v: VerificationDef) => {
    const t = get(v);
    return v.kind.type === 'checkbox' ? t.checked : v.kind.type === 'number' ? DECIMAL.test(t.number.trim()) : v.kind.type === 'text' ? !!t.text.trim() : v.kind.type === 'part' ? t.checked : t.photos.length > 0;
  };
  const blockers = $derived(verifications.filter((v) => !v.optional && !satisfied(v)).map((v) => checkName(v)));
  const placed = $derived(images.filter((i) => instructions.includes(imageUrl(i.sha256))));
  const unplaced = $derived(images.filter((i) => !placed.includes(i)));
  // If the step changes so it can't be complete any more, the preview says so.
  $effect(() => {
    if (blockers.length) completed = false;
  });
</script>

<div class="step-preview stack">
  <p class="preview-note small">Preview of {number}: try it as the person running it. Nothing here is saved; switching back to Write clears it.</p>
  <h3 class="preview-title"><span class="num">{number}</span> {title || 'Untitled'}</h3>

  {#if instructions.trim()}
    <Markdown source={instructions} onimage={(src, alt) => (viewing = { src, alt })} />
  {:else}
    <p class="muted small">No instructions.</p>
  {/if}
  {#if unplaced.length}
    <div class="images-strip">
      {#each unplaced as img (img.sha256)}
        <button class="thumb" aria-label={`Open image ${img.alt}`} onclick={() => (viewing = { src: imageUrl(img.sha256), alt: img.alt })}><img src={imageUrl(img.sha256)} alt="" /></button>
      {/each}
    </div>
  {/if}

  {#each verifications as v (v.id)}
    {@const t = get(v)}
    {@const label = checkName(v)}
    <div class="vinput" class:required={!v.optional}>
      {#if v.kind.type === 'checkbox'}
        <button class="check-row" role="checkbox" aria-checked={get(v).checked} aria-required={!v.optional} onclick={() => update(v, { checked: !get(v).checked })}>
          <span class="check-box" aria-hidden="true">{get(v).checked ? '✓' : ''}</span>
          <span class="grow">{label}</span>
          {#if v.optional}<span class="tag tag-muted">Optional</span>{/if}
        </button>
      {:else if v.kind.type === 'number'}
        {@const kind = v.kind}
        {@const range = rangeState(kind, t.number)}
        {@const invalid = t.number.trim() !== '' && !DECIMAL.test(t.number.trim())}
        <label class="stack-tight">
          <span class="vlabel">{label}{#if v.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
          <span class="row">
            <input class="number-input" inputmode="decimal" autocomplete="off" aria-required={!v.optional} class:invalid class:out={range === 'out'} class:in={range === 'in'} value={t.number} oninput={(e) => update(v, { number: (e.currentTarget as HTMLInputElement).value })} />
            {#if kind.unit}<span class="muted">{kind.unit}</span>{/if}
            {#if kind.min === null || kind.min.startsWith('-')}
              <button type="button" class="button sign-btn" aria-label="Change sign (plus or minus)" onclick={() => update(v, { number: t.number.trim().startsWith('-') ? t.number.trim().slice(1) : `-${t.number.trim()}` })}>±</button>
            {/if}
          </span>
          <span class="small" aria-live="polite">
            {#if invalid}<span class="field-error">Numbers only, like 1.25</span>
            {:else if range === 'out'}<span class="range-out">Out of range. It would be flagged as an issue.</span> <span class="muted">{specText(kind)}</span>
            {:else if range === 'in'}<span class="range-in">In range.</span> <span class="muted">{specText(kind)}</span>
            {:else if specText(kind)}<span class="muted">{specText(kind)}</span>{/if}
          </span>
        </label>
      {:else if v.kind.type === 'part'}
        <!-- The real check picks from this run's stock; a preview has none, so it only stands in. -->
        <div class="stack-tight">
          <span class="vlabel">{label}{#if v.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
          <p class="small muted">The person running picks which stock they used, from a list or by scanning its label.</p>
          <button type="button" class="check-row" role="checkbox" aria-checked={t.checked} onclick={() => update(v, { checked: !t.checked })}>
            <span class="check-box" aria-hidden="true">{t.checked ? '✓' : ''}</span>
            <span class="grow">Pretend I picked it</span>
          </button>
        </div>
      {:else if v.kind.type === 'text'}
        <label class="stack-tight">
          <span class="vlabel">{label}{#if v.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
          <textarea rows="2" maxlength="10000" aria-required={!v.optional} value={t.text} oninput={(e) => update(v, { text: (e.currentTarget as HTMLTextAreaElement).value })}></textarea>
        </label>
      {:else}
        <div class="stack-tight">
          <span class="vlabel">{label}{#if v.optional}<span class="tag tag-muted">Optional</span>{/if}</span>
          {#if t.photos.length}
            <div class="images-strip">
              {#each t.photos as url, i (url)}
                <span class="thumb thumb-removable">
                  <img src={url} alt={`Test photo ${i + 1}`} />
                  <button type="button" class="thumb-remove" aria-label={`Remove test photo ${i + 1}`} onclick={() => removePhoto(v, url)}>✕</button>
                </span>
              {/each}
            </div>
          {/if}
          <div class="row wrap">
            {#if isPhone}
              <label class="button primary">
                📷 Take photo
                <input type="file" accept="image/*" capture="environment" class="sr-only" aria-label={`Take a test photo for ${label}`} onchange={(e) => addPhotos(v, e.currentTarget as HTMLInputElement)} />
              </label>
            {/if}
            <label class="button">
              Add photos
              <input type="file" accept="image/*" multiple class="sr-only" aria-label={`Add test photos for ${label}`} onchange={(e) => addPhotos(v, e.currentTarget as HTMLInputElement)} />
            </label>
          </div>
        </div>
      {/if}
    </div>
  {/each}

  <div class="preview-actions row wrap">
    {#if completed}
      <span class="tag tag-ok">Would be completed</span>
      <button class="button" onclick={() => (completed = false)}>Undo</button>
    {:else}
      {#if blockers.length}<span class="small muted grow">To complete: {blockers.join(', ')}</span>{:else}<span class="grow"></span>{/if}
      <button class="button primary" disabled={blockers.length > 0} onclick={() => (completed = true)}>Complete</button>
    {/if}
  </div>
</div>

<ImageViewer bind:image={viewing} />
