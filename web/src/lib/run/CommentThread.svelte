<script lang="ts">
  import { uuidv7 } from '../ids';
  import { uploadImage } from '../images/upload';
  import { imageUrl } from '../markdown';
  import { session } from '../session.svelte';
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
    busy = true;
    for (const f of files) {
      const up = await feedback.attempt(() => uploadImage(procedureId, f, false));
      if (up) images = [...images, up.attachment];
    }
    busy = false;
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

<section class="stack-tight comments" aria-label="Comments">
  <h3 class="small muted">Comments</h3>
  {#each comments as c (c.id)}
    <article class="comment">
      <div class="row wrap small">
        <strong>{conn.name(c.by)}</strong>
        {#if c.versions.length > 1}<span class="muted">· edited</span>{/if}
        <span class="grow"></span>
        {#if conn.canEdit && c.by === session.me?.id}
          <button class="link" onclick={() => (editing = { id: c.id, text: c.versions.at(-1) ?? '' })}>Edit</button>
          <button class="link" onclick={() => hide(c.id)}>Hide</button>
        {/if}
      </div>
      {#if editing?.id === c.id}
        <form class="stack-tight" onsubmit={saveEdit}>
          <textarea bind:value={editing.text} rows="2" maxlength="5000" aria-label="Edit comment"></textarea>
          <div class="row"><button class="button primary">Save</button><button type="button" class="button" onclick={() => (editing = null)}>Cancel</button></div>
        </form>
      {:else}
        <p class="pre">{c.versions.at(-1)}</p>
      {/if}
      {#if c.images.length}
        <div class="images-strip">
          {#each c.images as img (img.sha256)}<a class="thumb" href={imageUrl(img.sha256)} target="_blank" rel="noopener noreferrer"><img src={imageUrl(img.thumb_sha256)} alt="Comment attachment" /></a>{/each}
        </div>
      {/if}
    </article>
  {:else}
    <p class="muted small">No comments.</p>
  {/each}

  {#if conn.canEdit}
    <form class="stack-tight" onsubmit={post}>
      <label><span class="sr-only">Add a comment</span><textarea bind:value={text} rows="2" maxlength="5000" placeholder="Add a comment"></textarea></label>
      {#if images.length}<p class="small muted">{images.length} photo{images.length === 1 ? '' : 's'} attached</p>{/if}
      <div class="row wrap">
        <button class="button primary" disabled={busy || !text.trim()}>Comment</button>
        <label class="button">
          Attach photo
          <input type="file" accept="image/*" multiple class="sr-only" aria-label="Attach photos to this comment" onchange={(e) => attach(e.currentTarget as HTMLInputElement)} />
        </label>
      </div>
    </form>
  {/if}
</section>
