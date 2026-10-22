<script lang="ts">
  import { renderMarkdown } from '../markdown';

  // Sanitized Markdown (EDIT-06). Images open full screen with pinch-zoom (EDIT-07).
  let { source, onimage }: { source: string; onimage?: (src: string, alt: string) => void } = $props();
  const html = $derived(renderMarkdown(source));

  function click(e: MouseEvent) {
    const img = (e.target as HTMLElement).closest('img');
    if (img && onimage) {
      e.preventDefault();
      onimage(img.getAttribute('src') ?? '', img.getAttribute('alt') ?? '');
    }
  }
</script>

<!-- Sanitized by DOMPurify in renderMarkdown. Clicks only open images, which also work from the image viewer. -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="markdown" onclick={click}>{@html html}</div>
