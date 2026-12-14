<script lang="ts">
  import ImageViewer from '../components/ImageViewer.svelte';
  import { uuidv7 } from '../ids';
  import { uploadImage } from '../images/upload';
  import { imageUrl } from '../markdown';
  import { session } from '../session.svelte';
  import { formatTime } from '../time';
  import { confirmAction, feedback } from '../ui/feedback.svelte';
  import type { RunConnection } from './connection.svelte';
  import type { ImageAttachment } from './events';

  // RUN-20/21: a comment thread per node. Editors can comment while the run is open and after
  // it's completed; viewers read only. Edits keep every version; hiding keeps history.
  let { conn, nodeId, procedureId }: { conn: RunConnection; nodeId: string; procedureId: string } = $props();

  const comments = $derived(Object.values(conn.run?.state.comments ?? {}).filter((c) => c.node_id === nodeId && !c.hidden));
  let text = $state('');
  let images = $state<ImageAttachment[]>([]);
  let busy = $state(false);
  let editing = $state<{ id: string; text: string } | null>(null);
  let uploading = $state(0);
  const isPhone = typeof matchMedia !== 'undefined' && matchMedia('(pointer: coarse)').matches;
  let viewing = $state<{ src: string; alt: string } | null>(null);
  // Closed until asked for: comments are extra, and the step's work should fill the screen. The
  // choice carries from step to step while the run is open.
  let open = $state(false);
  const fullTime = (ms: number) => new Date(ms).toLocaleString();

  /** Ctrl/⌘+Enter sends, like most chat and comment boxes. */
  function submitOnCtrlEnter(e: KeyboardEvent) {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      (e.currentTarget as HTMLTextAreaElement).form?.requestSubmit();
    }
  }

  async function post(e: SubmitEvent) {
    e.preventDefault();
    if (!text.trim()) return;
    busy = true;
    const res = await conn.submit({ type: 'comment.added', payload: { node_id: nodeId, comment_id: uuidv7(), text: text.trim(), images } });
    busy = false;
    if (res[0]?.status === 'accepted') {
      text = '';
      images = [];
    }
  }

  async function attach(input: HTMLInputElement) {
    const files = Array.from(input.files ?? []);
    input.value = '';
    for (const f of files) {
      uploading++;
      const up = await feedback.attempt(() => uploadImage(procedureId, f, false));
      if (up) images = [...images, up.attachment];
      uploading--;
    }
  }

  async function saveEdit(e: SubmitEvent) {
    e.preventDefault();
    if (!editing?.text.trim()) return;
    await conn.submit({ type: 'comment.edited', payload: { comment_id: editing.id, text: editing.text.trim() } });
    editing = null;
  }

  async function hide(id: string) {
    const ok = await confirmAction({ title: 'Hide this comment?', message: 'It disappears from the thread but stays in the run history.', confirmLabel: 'Hide', danger: true });
    if (ok) await conn.submit({ type: 'comment.hidden', payload: { comment_id: id } });
  }
</script>

<section class="stack-tight comments" aria-labelledby={`comments-${nodeId}`}>
  <h3 class="comments-head" id={`comments-${nodeId}`}>
    <button class="comments-toggle" aria-expanded={open} aria-controls={`comments-body-${nodeId}`} onclick={() => (open = !open)}>
      <svg class="chevron" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"
        ><path d="M6 3.5 10.5 8 6 12.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg
      >
      Additional Comments
      {#if comments.length}<span class="count-badge" aria-label={`${comments.length} so far`}>{comments.length}</span>{/if}
      <span class="tag tag-muted">optional</span>
    </button>
  </h3>
  {#if open}
  <div class="stack-tight" id={`comments-body-${nodeId}`}>
  {#each comments as c (c.id)}
    <article class="comment">
      <div class="row wrap small">
        <strong>{conn.name(c.by)}</strong>
        {#if conn.eventTime(c.id)}
          {@const at = conn.eventTime(c.id)!}<time class="muted" datetime={new Date(at).toISOString()} title={fullTime(at)}>{formatTime(at)}</time>
        {/if}
        {#if c.versions.length > 1}<span class="muted">· edited</span>{/if}
        <span class="grow"></span>
        {#if conn.canEdit && c.by === session.me?.id}
          <button class="link" onclick={() => (editing = { id: c.id, text: c.versions.at(-1) ?? '' })}>Edit</button>
          <button class="link" onclick={() => hide(c.id)}>Hide</button>
        {/if}
      </div>
      {#if editing?.id === c.id}
        <form class="stack-tight" onsubmit={saveEdit}>
          <textarea bind:value={editing.text} rows="2" maxlength="5000" aria-label="Edit comment" onkeydown={submitOnCtrlEnter}></textarea>
          <div class="row"><button type="button" class="button" onclick={() => (editing = null)}>Cancel</button><button class="button primary">Save</button></div>
        </form>
      {:else}
        <p class="pre">{c.versions.at(-1)}</p>
      {/if}
      {#if c.images.length}
        <div class="images-strip">
          {#each c.images as img, i (img.sha256)}
            <button class="thumb" aria-label={`Open photo ${i + 1} of ${c.images.length} from ${conn.name(c.by)}`} onclick={() => (viewing = { src: imageUrl(img.sha256), alt: `Photo from ${conn.name(c.by)}` })}>
              <img src={imageUrl(img.thumb_sha256)} alt="" loading="lazy" />
            </button>
          {/each}
        </div>
      {/if}
    </article>
  {:else}
    <p class="muted small">No comments yet. Add one if something’s worth noting; it isn’t needed to complete the step.</p>
  {/each}

  {#if conn.canEdit}
    <form class="stack-tight" onsubmit={post}>
      <label><span class="sr-only">Add a comment</span><textarea bind:value={text} rows="2" maxlength="5000" placeholder="Add a comment" onkeydown={submitOnCtrlEnter}></textarea></label>
      {#if images.length || uploading}
        <div class="images-strip">
          {#each images as img, i (img.sha256)}
            <span class="thumb thumb-removable">
              <img src={imageUrl(img.thumb_sha256)} alt={`Attached photo ${i + 1}`} />
              <button type="button" class="thumb-remove" aria-label={`Remove attached photo ${i + 1}`} onclick={() => (images = images.filter((x) => x !== img))}>✕</button>
            </span>
          {/each}
          {#if uploading}<span class="thumb thumb-busy" role="status">Uploading {uploading}…</span>{/if}
        </div>
      {/if}
      <div class="row wrap">
        {#if isPhone}
          <label class="button">
            📷 Take photo
            <input type="file" accept="image/*" capture="environment" class="sr-only" aria-label="Take a photo for this comment" onchange={(e) => attach(e.currentTarget as HTMLInputElement)} />
          </label>
        {/if}
        <label class="button">
          {isPhone ? 'Add photos' : 'Attach photo'}
          <input type="file" accept="image/*" multiple class="sr-only" aria-label="Attach photos to this comment" onchange={(e) => attach(e.currentTarget as HTMLInputElement)} />
        </label>
        <span class="grow"></span>
        <button class="button primary" disabled={busy || uploading > 0 || !text.trim()}>Comment</button>
      </div>
    </form>
  {/if}
  </div>
  {/if}
</section>

<ImageViewer bind:image={viewing} />
