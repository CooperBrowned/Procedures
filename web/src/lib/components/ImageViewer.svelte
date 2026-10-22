<script lang="ts">
  import Dialog from './Dialog.svelte';

  // EDIT-07: full-screen image with pinch-zoom (the browser's own zoom inside a scrollable box).
  let { image = $bindable(null), details }: { image: { src: string; alt: string } | null; details?: import('svelte').Snippet } = $props();
  let open = $state(false);
  let zoomed = $state(false);

  $effect(() => {
    open = image !== null;
    zoomed = false;
  });
  $effect(() => {
    if (!open) image = null;
  });
</script>

<Dialog bind:open title={image?.alt || 'Image'}>
  {#if image}
    <div class="viewer" class:zoomed>
      <button class="viewer-hit" onclick={() => (zoomed = !zoomed)} aria-label={zoomed ? 'Zoom out' : 'Zoom in'}>
        <img src={image.src} alt={image.alt} />
      </button>
    </div>
    {#if details}{@render details()}{/if}
    <a class="button" href={image.src} target="_blank" rel="noopener noreferrer">Open original</a>
  {/if}
</Dialog>
