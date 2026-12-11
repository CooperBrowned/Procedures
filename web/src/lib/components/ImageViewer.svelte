<script lang="ts">
  import { tick } from 'svelte';

  // EDIT-07: full-screen image. It opens fitted to the screen; a click (or Enter) zooms to full size
  // around the point clicked, and drag pans. A click outside the image, Escape or ✕ closes it, as
  // on most sites. Phones also get the browser's own pinch-zoom.
  let { image = $bindable(null), details }: { image: { src: string; alt: string } | null; details?: import('svelte').Snippet } = $props();

  let el: HTMLDialogElement | undefined = $state();
  let stage: HTMLDivElement | undefined = $state();
  let img: HTMLImageElement | undefined = $state();
  let stageW = $state(0);
  let stageH = $state(0);
  let natural = $state({ w: 0, h: 0 });
  let zoomed = $state(false);

  $effect(() => {
    if (!el) return;
    if (image && !el.open) {
      zoomed = false;
      natural = { w: 0, h: 0 };
      el.showModal();
    } else if (!image && el.open) el.close();
  });

  // A cached picture can finish loading before the handler is attached.
  $effect(() => {
    if (img?.complete && img.naturalWidth && !natural.w) natural = { w: img.naturalWidth, h: img.naturalHeight };
  });

  // Fitted: as large as the screen allows without enlarging past its own size. Zoomed: full size,
  // or twice the fitted size when the picture is barely larger than the screen.
  const fit = $derived.by(() => {
    if (!natural.w || !stageW || !stageH) return { w: 0, h: 0 };
    const s = Math.min(1, stageW / natural.w, stageH / natural.h);
    return { w: natural.w * s, h: natural.h * s };
  });
  const zoomW = $derived(Math.max(natural.w, fit.w * 2));

  async function toggle(e: MouseEvent) {
    if (moved || !stage || !img) return;
    if (zoomed) {
      zoomed = false;
      return;
    }
    // Keep the point clicked under the pointer (the centre, from the keyboard).
    const r = img.getBoundingClientRect();
    const px = e.detail ? e.clientX : r.left + r.width / 2;
    const py = e.detail ? e.clientY : r.top + r.height / 2;
    const fx = (px - r.left) / r.width;
    const fy = (py - r.top) / r.height;
    zoomed = true;
    await tick();
    const z = img.getBoundingClientRect();
    stage.scrollLeft += z.left + fx * z.width - px;
    stage.scrollTop += z.top + fy * z.height - py;
  }

  // Drag to pan when zoomed (mouse; touch scrolls natively). A drag isn't a click.
  let drag: { x: number; y: number; left: number; top: number } | null = null;
  let moved = false;
  function down(e: PointerEvent) {
    moved = false;
    if (!zoomed || e.pointerType !== 'mouse' || !stage) return;
    drag = { x: e.clientX, y: e.clientY, left: stage.scrollLeft, top: stage.scrollTop };
  }
  function move(e: PointerEvent) {
    if (!drag || !stage) return;
    const dx = e.clientX - drag.x;
    const dy = e.clientY - drag.y;
    if (Math.abs(dx) + Math.abs(dy) > 4) moved = true;
    stage.scrollLeft = drag.left - dx;
    stage.scrollTop = drag.top - dy;
  }
  function up() {
    drag = null;
    setTimeout(() => (moved = false));
  }

  function backdrop(e: MouseEvent) {
    if (moved) return;
    if (e.target === e.currentTarget) image = null;
  }
</script>

<dialog bind:this={el} class="lightbox" aria-label={image?.alt || 'Image'} onclose={() => (image = null)}>
  {#if image}
    <div class="lightbox-bar">
      <span class="lightbox-title">{image.alt || 'Image'}</span>
      <a class="lightbox-link" href={image.src} target="_blank" rel="noopener noreferrer">Open original</a>
      <button class="lightbox-close" aria-label="Close" onclick={() => (image = null)}>✕</button>
    </div>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="lightbox-stage"
      class:zoomed
      bind:this={stage}
      bind:clientWidth={stageW}
      bind:clientHeight={stageH}
      onclick={backdrop}
      onpointerdown={down}
      onpointermove={move}
      onpointerup={up}
      onpointercancel={up}
    >
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="lightbox-canvas" onclick={backdrop}>
        <button class="lightbox-hit" aria-label={zoomed ? 'Zoom out' : 'Zoom in'} onclick={toggle}>
          <img
            bind:this={img}
            src={image.src}
            alt={image.alt}
            draggable="false"
            onload={() => img && (natural = { w: img.naturalWidth, h: img.naturalHeight })}
            style:width={natural.w ? `${zoomed ? zoomW : fit.w}px` : undefined}
            style:max-width={natural.w ? 'none' : `${stageW}px`}
            style:max-height={natural.w ? 'none' : `${stageH}px`}
          />
        </button>
      </div>
    </div>
    {#if details}<div class="lightbox-details">{@render details()}</div>{/if}
  {/if}
</dialog>
