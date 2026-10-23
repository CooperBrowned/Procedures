// Live drag-to-reorder (EDIT-03) for steps, substeps and verifications.
//
// The dragged row follows the pointer and the other rows slide out of its way as it passes
// them, the way iOS and Google lists reorder. All of it is CSS transforms set straight on the
// elements, so a drag never re-renders anything until the drop, which is one document change.
//
// Items are the elements in `container` marked with `data-sort-group={group}` plus:
//   data-sort-kind    "step" | "sub" | "tail" (a tail is extra UI at the end of a step's block,
//                     e.g. "+ Substep", that moves with the step but isn't a place to drop)
//   data-sort-id      the item's id
//   data-sort-parent  the step it belongs to (a step's own id for steps and tails)
// A flat list (verifications) is all "step" items.

export interface SortTarget {
  /** Null for a step; the step it now belongs to for a substep. */
  parent: string | null;
  /** Position among its new siblings, counted without the dragged item. */
  index: number;
}

interface Item {
  el: HTMLElement;
  kind: string;
  id: string;
  parent: string;
  top: number;
  bottom: number;
}

const EDGE = 56; // px from a scroll edge where dragging scrolls
const MAX_SPEED = 16; // px per frame

export function startSort(opts: {
  event: PointerEvent;
  handle: HTMLElement;
  container: HTMLElement;
  group: string;
  id: string;
  /** The scrolling box the list is in; null for the page. */
  scroller?: HTMLElement | null;
  /** Pixels at the top of the window covered by sticky bars (page scrolling only; default: the top bar). */
  topInset?: number;
  /** Where the pointer is now, when the drag starts after it has already moved (a drag threshold). */
  at?: number;
  ondrop: (target: SortTarget) => void;
}) {
  const { event, handle, container, group, id, scroller = null, at, ondrop } = opts;
  const topInset = opts.topInset ?? (scroller ? 0 : parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--topbar-h')) || 0);
  const scrollPos = () => (scroller ? scroller.scrollTop : window.scrollY);
  const scroll0 = scrollPos();
  const startY = event.clientY;

  const items: Item[] = Array.from(container.querySelectorAll<HTMLElement>(`[data-sort-group="${CSS.escape(group)}"]`)).map((el) => {
    const r = el.getBoundingClientRect();
    return {
      el,
      kind: el.dataset.sortKind ?? 'step',
      id: el.dataset.sortId ?? '',
      parent: el.dataset.sortParent ?? '',
      top: r.top + scroll0,
      bottom: r.bottom + scroll0,
    };
  });
  const self = items.find((i) => i.id === id && i.kind !== 'tail');
  if (!self) return;
  const isStep = self.kind === 'step';
  const block = isStep ? items.filter((i) => i.parent === id) : [self];
  const others = items.filter((i) => !block.includes(i));
  if (!others.length) return; // nothing to reorder against
  const blockTop = Math.min(...block.map((i) => i.top));
  const blockBottom = Math.max(...block.map((i) => i.bottom));
  const k0 = others.filter((i) => i.top < blockTop).length;
  const next = others[k0];
  const prev = others[k0 - 1];
  const gap = next ? next.top - blockBottom : prev ? blockTop - prev.bottom : 0;
  const shift = blockBottom - blockTop + Math.max(0, gap);

  // Where the block's top would sit in slot k (before others[k]), measured as if it had been
  // lifted out of the list. It takes whichever slot its top is nearest, so it swaps with a
  // neighbour once it's halfway past it, in either direction.
  const lifted = (j: number) => (j >= k0 ? shift : 0);
  const slotTop = (k: number) =>
    k < others.length ? others[k]!.top - lifted(k) : others[k - 1]!.bottom - lifted(k - 1) + Math.max(0, gap);
  const valid = (k: number) =>
    isStep ? k === others.length || others[k]!.kind === 'step' : k >= 1 && others[k - 1]!.kind !== 'tail';
  const slots = Array.from({ length: others.length + 1 }, (_, k) => k).filter(valid);

  let k = k0;
  let lastY = at ?? startY;
  let frame = 0;
  let done = false;
  const applied = new Map<HTMLElement, number>();
  const move = (el: HTMLElement, y: number) => {
    if (applied.get(el) === y) return;
    applied.set(el, y);
    el.style.transform = y ? `translate3d(0, ${y}px, 0)` : '';
  };

  container.classList.add('sorting');
  for (const b of block) b.el.classList.add('sort-lifted');

  function update() {
    const dy = lastY - startY + scrollPos() - scroll0;
    const top = blockTop + dy;
    let best = k;
    let bestDist = Infinity;
    for (const s of slots) {
      const d = Math.abs(top - slotTop(s));
      if (d < bestDist) {
        best = s;
        bestDist = d;
      }
    }
    k = best;
    for (const b of block) move(b.el, dy);
    others.forEach((o, j) => move(o.el, j >= k && j < k0 ? shift : j >= k0 && j < k ? -shift : 0));
  }

  // Scroll while the pointer is held near an edge, even when it isn't moving.
  function autoscroll() {
    frame = requestAnimationFrame(autoscroll);
    if (Math.abs(lastY - startY) < 6) return; // not until the drag has really begun
    const top = scroller ? scroller.getBoundingClientRect().top : topInset;
    const bottom = scroller ? scroller.getBoundingClientRect().bottom : window.innerHeight;
    let v = 0;
    if (lastY < top + EDGE) v = -Math.ceil(((top + EDGE - lastY) / EDGE) * MAX_SPEED);
    else if (lastY > bottom - EDGE) v = Math.ceil(((lastY - bottom + EDGE) / EDGE) * MAX_SPEED);
    if (!v) return;
    const before = scrollPos();
    if (scroller) scroller.scrollTop += v;
    else window.scrollBy(0, v);
    if (scrollPos() !== before) update();
  }

  function onMove(e: PointerEvent) {
    if (e.pointerId !== event.pointerId) return;
    lastY = e.clientY;
    update();
  }

  function finish(commit: boolean) {
    if (done) return;
    done = true;
    cancelAnimationFrame(frame);
    handle.removeEventListener('pointermove', onMove);
    handle.removeEventListener('pointerup', onUp);
    handle.removeEventListener('pointercancel', onCancel);
    handle.removeEventListener('lostpointercapture', onCancel);
    window.removeEventListener('keydown', onKey, true);
    // Dropping the class first turns transitions off, so rows don't animate back from where the
    // drop is about to put them.
    container.classList.remove('sorting');
    for (const i of items) {
      i.el.classList.remove('sort-lifted');
      i.el.style.transform = '';
    }
    if (!commit || k === k0) return;
    const before = others.slice(0, k);
    if (isStep) {
      ondrop({ parent: null, index: before.filter((i) => i.kind === 'step').length });
    } else {
      const parent = others[k - 1]!.parent;
      ondrop({ parent, index: before.filter((i) => i.kind === 'sub' && i.parent === parent).length });
    }
  }

  const onUp = (e: PointerEvent) => e.pointerId === event.pointerId && finish(true);
  const onCancel = () => finish(false);
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== 'Escape') return;
    e.preventDefault();
    e.stopPropagation();
    finish(false);
  };

  handle.setPointerCapture(event.pointerId);
  handle.addEventListener('pointermove', onMove);
  handle.addEventListener('pointerup', onUp);
  handle.addEventListener('pointercancel', onCancel);
  handle.addEventListener('lostpointercapture', onCancel);
  window.addEventListener('keydown', onKey, true);
  frame = requestAnimationFrame(autoscroll);
  if (lastY !== startY) update();
}
