// A side list (the steps beside a run or a draft) that scrolls inside itself and never makes the
// page scroll. Its height is the space from where it starts on screen to the bottom of the window,
// less `reserve` (a bar docked at the bottom, the page's bottom margin). It's sticky, so that space
// grows as the page scrolls up past the header, and the list grows with it.

export function fitToViewport(el: HTMLElement, reserve: () => number = () => 0) {
  let frame = 0;
  const fit = () => {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => {
      const top = Math.max(el.getBoundingClientRect().top, 0);
      el.style.maxHeight = `${Math.max(160, Math.floor(window.innerHeight - top - reserve()))}px`;
    });
  };
  fit();
  addEventListener('scroll', fit, { passive: true });
  addEventListener('resize', fit);
  // The header above can change height (a banner appears, a title wraps).
  const ro = new ResizeObserver(fit);
  ro.observe(document.body);
  return {
    destroy() {
      cancelAnimationFrame(frame);
      removeEventListener('scroll', fit);
      removeEventListener('resize', fit);
      ro.disconnect();
    },
  };
}
