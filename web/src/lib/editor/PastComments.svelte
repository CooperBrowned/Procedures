<script lang="ts">
  import ImageViewer from '../components/ImageViewer.svelte';
  import { imageUrl } from '../markdown';
  import { navigate } from '../router.svelte';
  import type { PastComment } from '../run/api';
  import { formatTime } from '../time';

  // What people said about this step in earlier runs, so the next revision can answer it. Step
  // ids carry over from revision to revision, so a comment follows its step even if it's been
  // moved or renamed. Read-only: comments are added in runs.
  let { comments, nodeId, number }: { comments: PastComment[]; nodeId: string; number: string } = $props();

  let open = $state(false);
  let viewing = $state<{ src: string; alt: string } | null>(null);
  const who = (c: PastComment) => c.by_name ?? 'Someone';
  const runLabel = (c: PastComment) => `Rev ${c.letter} Run ${c.run_number ?? '?'}`;
  const fullTime = (ms: number) => new Date(ms).toLocaleString();
</script>

<section class="stack-tight comments past-comments" aria-labelledby={`past-${nodeId}`}>
  <h3 class="comments-head" id={`past-${nodeId}`}>
    <button class="comments-toggle" aria-expanded={open} aria-controls={`past-body-${nodeId}`} onclick={() => (open = !open)}>
      <svg class="chevron" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"
        ><path d="M6 3.5 10.5 8 6 12.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg
      >
      Comments from past runs
      <span class="count-badge" aria-label={`${comments.length} on step ${number}`}>{comments.length}</span>
    </button>
  </h3>
  {#if open}
    <div class="stack-tight" id={`past-body-${nodeId}`}>
      {#each comments as c (c.id)}
        <article class="comment">
          <div class="row wrap small">
            <strong>{who(c)}</strong>
            <a href={`/r/${c.run_id}`} onclick={navigate} title={c.run_name}>{runLabel(c)}</a>
            {#if c.created_ms}<time class="muted" datetime={new Date(c.created_ms).toISOString()} title={fullTime(c.created_ms)}>{formatTime(c.created_ms)}</time>{/if}
            {#if c.edited}<span class="muted">· edited</span>{/if}
          </div>
          <p class="pre">{c.text}</p>
          {#if c.images.length}
            <div class="images-strip">
              {#each c.images as img, i (img.sha256)}
                <button class="thumb" aria-label={`Open photo ${i + 1} of ${c.images.length} from ${who(c)}`} onclick={() => (viewing = { src: imageUrl(img.sha256), alt: `Photo from ${who(c)}` })}>
                  <img src={imageUrl(img.thumb_sha256)} alt="" loading="lazy" />
                </button>
              {/each}
            </div>
          {/if}
        </article>
      {/each}
    </div>
  {/if}
</section>

<ImageViewer bind:image={viewing} />
