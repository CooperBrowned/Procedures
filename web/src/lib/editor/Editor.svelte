<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type * as Y from 'yjs';
  import { library, type ListItem, type RevisionSummary } from '../api';
  import Dialog from '../components/Dialog.svelte';
  import Menu, { type MenuItem } from '../components/Menu.svelte';
  import RevisionView from '../components/RevisionView.svelte';
  import { router } from '../router.svelte';
  import { formatTime } from '../time';
  import { confirmAction, feedback, toast } from '../ui/feedback.svelte';
  import { fitToViewport } from '../ui/fit';
  import { media } from '../ui/media.svelte';
  import { copyNodes, nodesFromHtml, readClipboardNodes } from './clipboard';
  import { imageFiles, insertImages } from './images';
  import type { DraftConnection, DraftState } from './connection';
  import type { NodeDef, RevisionContent } from './content';
  import {
    addNode,
    deleteNodes,
    demote,
    insertNodes,
    moveNode,
    nodesOf,
    nodeTouched,
    nudgeNode,
    outline,
    promote,
    readMake,
    readNode,
    replaceContent,
    toContent,
    targetAfter,
    type InsertTarget,
    type OutlineNode,
  } from './doc';
  import { MakeState, provideMake } from './make.svelte';
  import MakePanel from './MakePanel.svelte';
  import NodeCard from './NodeCard.svelte';
  import { providePastComments } from './past-comments.svelte';
  import { revisionApi, type Snapshot } from './revisions';
  import { startSort } from './sortable';
  import { createUndoManager, provideUndo, useUndoable } from './undo';

  let {
    conn,
    procedureId,
    revisionId,
    workspaceId = null,
    stepCount = $bindable(0),
  }: { conn: DraftConnection; procedureId: string; revisionId: string; workspaceId?: string | null; stepCount?: number } = $props();

  // svelte-ignore state_referenced_locally
  const make = provideMake(new MakeState(workspaceId));
  // svelte-ignore state_referenced_locally
  const pastFor = providePastComments(procedureId);

  let steps = $state<OutlineNode[]>([]);
  let version = $state(0);
  let status = $state<DraftState>({ status: 'connecting', synced: false, role: null, inactive: false, key: null, peers: [], error: null });
  let selected = $state(new Set<string>());
  const editable = $derived(status.status === 'online' && status.synced && !status.inactive && (status.role === 'editor' || status.role === 'owner'));

  // ---- Which step is being edited ------------------------------------------------------------
  // Wide screens show it beside the step list; phones show it as the one open card. It's in the
  // address (?n=), so a reload or a shared link opens it.

  const flat = $derived(
    steps.flatMap((s, si) => [
      { node: s, number: `${si + 1}`, parent: null as OutlineNode | null },
      ...s.children.map((c, ci) => ({ node: c, number: `${si + 1}.${ci + 1}`, parent: s as OutlineNode | null })),
    ]),
  );
  const currentId = $derived.by(() => {
    const n = router.param('n');
    return n && flat.some((f) => f.node.id === n) ? n : (flat[0]?.node.id ?? null);
  });
  const currentIndex = $derived(flat.findIndex((f) => f.node.id === currentId));
  const current = $derived(currentIndex >= 0 ? flat[currentIndex] : undefined);

  function show(id: string | undefined) {
    if (id) router.go(`${router.path}?n=${encodeURIComponent(id)}`, { replace: true });
  }

  $effect(() => {
    stepCount = steps.length;
  });

  /** Open step `number` ("2" or "2.1") and bring it into view, e.g. from a lock refusal. */
  export async function showStep(number: string) {
    const f = flat.find((x) => x.number === number);
    if (!f) return;
    show(f.node.id);
    await tick();
    document.querySelector(`article[data-node-id="${f.node.id}"]`)?.scrollIntoView({ block: 'start', behavior: 'smooth' });
  }

  const titleOf = (n: OutlineNode) => {
    void version;
    return (n.map.get('title') as Y.Text | undefined)?.toString().trim() ?? '';
  };

  const allNodes = () => steps.flatMap((s) => [s, ...s.children]);

  // ---- Phones: one step open at a time, so the page never becomes one huge scroll ------------

  let phoneClosed = $state(false);
  const isOpen = (id: string) => id === currentId && !phoneClosed;

  async function scrollToCard(id: string) {
    await tick();
    document.querySelector(`.outline [data-node-id="${id}"]`)?.scrollIntoView({ block: 'start', behavior: 'smooth' });
  }

  function toggle(id: string) {
    if (isOpen(id)) {
      phoneClosed = true;
      return;
    }
    phoneClosed = false;
    show(id);
    scrollToCard(id);
  }

  // ---- Undo / redo of this person's own changes ---------------------------------------------

  let undoManager = $state<Y.UndoManager | null>(null);
  let canUndo = $state(false);
  let canRedo = $state(false);
  provideUndo(() => undoManager);
  const undoable = useUndoable();

  $effect(() => {
    const doc = conn.doc;
    const m = createUndoManager(nodesOf(doc));
    const update = () => {
      canUndo = m.undoStack.length > 0;
      canRedo = m.redoStack.length > 0;
    };
    // Each undo step remembers which step it changed, so undoing or redoing it goes there.
    const remember = (item: { meta: Map<unknown, unknown> }, changed: Parameters<typeof nodeTouched>[1]) => {
      const id = touchedHint ?? nodeTouched(doc, changed);
      touchedHint = null;
      if (id) item.meta.set('node', id);
      update();
    };
    m.on('stack-item-added', (e) => remember(e.stackItem, e.changedParentTypes));
    m.on('stack-item-updated', (e) => remember(e.stackItem, e.changedParentTypes));
    m.on('stack-item-popped', (e) => {
      update();
      const id = e.stackItem.meta.get('node');
      if (typeof id === 'string') reveal(id);
    });
    m.on('stack-cleared', update);
    undoManager = m;
    return () => {
      m.destroy();
      undoManager = null;
    };
  });

  /** Set just before a change whose step the document can't tell afterwards (a delete). */
  let touchedHint: string | null = null;

  /** Go to a step that just changed (after undo or redo): open it and bring it into view. */
  async function reveal(id: string) {
    if (!allNodes().some((n) => n.id === id)) return;
    show(id);
    phoneClosed = false;
    await tick();
    if (media.wide) navList?.querySelector(`[data-row="${id}"]`)?.scrollIntoView({ block: 'nearest' });
    else scrollToCard(id);
  }

  /** A change to the steps themselves, as its own undo step (not merged with typing just before). */
  function structural<T>(change: () => T): T {
    undoManager?.stopCapturing();
    const result = change();
    undoManager?.stopCapturing();
    return result;
  }

  // Steps whose substeps show in the step list: collapsed until opened, remembered for this
  // revision in this tab. The step being edited opens by itself when you go to one of its substeps.
  const navOpenKey = $derived(`procedures.navOpen.${revisionId}`);
  let navOpen = $state(new Set<string>());
  $effect(() => {
    try {
      navOpen = new Set(JSON.parse(sessionStorage.getItem(navOpenKey) ?? '[]'));
    } catch {
      navOpen = new Set();
    }
  });

  function setNavOpen(id: string, open: boolean) {
    if (navOpen.has(id) === open) return;
    const next = new Set(navOpen);
    if (open) next.add(id);
    else next.delete(id);
    navOpen = next;
    try {
      sessionStorage.setItem(navOpenKey, JSON.stringify([...next]));
    } catch {
      // ignore
    }
  }

  $effect(() => {
    const parent = current?.parent;
    if (parent) untrack(() => setNavOpen(parent.id, true));
  });

  const navVisible = $derived(flat.filter((f) => !f.parent || navOpen.has(f.parent.id)));

  /** Add a step or substep, open it and put the cursor in its title. */
  async function addAndFocus(parent: string | null, index?: number) {
    const id = structural(() => addNode(conn.doc, parent, index));
    show(id);
    phoneClosed = false;
    await tick();
    const field = document.querySelector<HTMLElement>(`[data-node-id="${id}"] .node-head :is(input:not([type=checkbox]), textarea)`);
    field?.scrollIntoView({ block: 'center', behavior: 'smooth' });
    field?.focus({ preventScroll: true });
  }

  /** A new step right after the one being edited (or its step, for a substep). */
  function addStep() {
    const top = current ? (current.parent ?? current.node) : null;
    const i = top ? steps.findIndex((s) => s.id === top.id) : -1;
    addAndFocus(null, i >= 0 ? i + 1 : undefined);
  }

  /** A new substep: at the end of the step being edited, or right after the substep being edited. */
  function addSubstep() {
    if (!current) return;
    if (current.parent) addAndFocus(current.parent.id, current.parent.children.findIndex((c) => c.id === current!.node.id) + 1);
    else addAndFocus(current.node.id);
  }

  $effect(() => {
    const c = conn;
    const refresh = () => {
      steps = outline(c.doc);
      version++;
      // MAKE-01..05: only a real change to the declaration or a linked check re-asks the server.
      const spec = readMake(c.doc);
      if (JSON.stringify(spec) !== JSON.stringify(make.spec)) make.spec = spec;
      const checks = toContent(c.doc)
        .steps.flatMap((n) => [n, ...n.children])
        .flatMap((n) => n.verifications.map((v) => v.input).filter((x): x is string => !!x));
      if (checks.join() !== make.checks.join()) make.checks = checks;
    };
    c.doc.on('update', refresh);
    const unsubscribe = c.subscribe((s) => (status = s));
    // untrack: refresh() reads `version` (version++); reading it here would make this effect
    // re-run on every change, forever.
    untrack(refresh);
    return () => {
      c.doc.off('update', refresh);
      unsubscribe();
    };
  });

  // ---- Selection, and what the step actions apply to (EDIT-19) ------------------------------

  /** Wide screens: show checkboxes in the step list even before anything is selected. */
  let selectMode = $state(false);

  function select(id: string, on: boolean) {
    const next = new Set(selected);
    if (on) next.add(id);
    else next.delete(id);
    selected = next;
  }

  function clearSelection() {
    selected = new Set();
    selectMode = false;
  }

  /** The step actions apply to the selected steps, or else to the step being edited. */
  const targets = (): OutlineNode[] => (selected.size ? allNodes().filter((n) => selected.has(n.id)) : current ? [current.node] : []);

  /** Nodes as content; a step brings its substeps, so a selected substep of a selected step isn't repeated. */
  function defsOf(nodes: OutlineNode[]): NodeDef[] {
    const ids = new Set(nodes.map((n) => n.id));
    return nodes.filter((n) => !(n.parent && ids.has(n.parent))).map(readNode);
  }

  async function copy(nodes: NodeDef[]) {
    if (!nodes.length) return;
    await feedback.attempt(async () => {
      await copyNodes(nodes);
      toast(`Copied ${nodes.length} step${nodes.length === 1 ? '' : 's'}`);
    });
  }

  const hasContent = (n: OutlineNode) => {
    const d = readNode(n);
    return d.title.trim() || d.instructions.trim() || d.verifications.length || d.children.length;
  };

  function remove(nodes: OutlineNode[]) {
    if (!nodes.length) return;
    const ids = new Set(nodes.map((n) => n.id));
    const gone = (f: (typeof flat)[number]) => ids.has(f.node.id) || (f.parent !== null && ids.has(f.parent.id));
    // Afterwards, edit the step just before the first one removed (or the one after).
    const first = flat.findIndex(gone);
    const next = [...flat.slice(0, first).reverse(), ...flat.slice(first)].find((f) => !gone(f));
    const editingGone = current ? gone(current) : false;
    const label = nodes.length === 1 ? 'Step deleted' : `${nodes.length} steps deleted`;
    touchedHint = nodes.find((n) => !(n.parent && ids.has(n.parent)))?.id ?? null;
    if (nodes.some(hasContent)) undoable(label, () => deleteNodes(conn.doc, [...ids]));
    else structural(() => deleteNodes(conn.doc, [...ids]));
    touchedHint = null;
    clearSelection();
    if (editingGone && next) show(next.node.id);
  }

  /** Copies right after the last of `nodes`, then edit the first copy. */
  function duplicate(nodes: OutlineNode[]) {
    if (!nodes.length) return;
    const defs = defsOf(nodes);
    const last = nodes.at(-1)!;
    // Steps with substeps can only go at step level (EDIT-20): after the last one's step.
    const after = defs.some((d) => d.children.length) && last.parent ? last.parent : last.id;
    const created: string[] = [];
    const error = structural(() => insertNodes(conn.doc, defs, targetAfter(conn.doc, after), created));
    if (error) {
      toast(error, 'error');
      return;
    }
    clearSelection();
    show(created[0]);
    toast(`Duplicated ${defs.length} step${defs.length === 1 ? '' : 's'}`);
  }

  function nudge(id: string, delta: -1 | 1) {
    report(structural(() => nudgeNode(conn.doc, id, delta)));
  }

  // ---- Keyboard: undo/redo anywhere in the editor; step actions in the step list -------------

  function onKey(e: KeyboardEvent) {
    // Not while a preview of this draft is on screen (the editor stays mounted underneath it).
    if (!root?.isConnected || root.closest('[hidden]')) return;
    if (!editable && !(e.ctrlKey || e.metaKey)) return;
    const t = e.target as HTMLElement;
    if (t.closest?.('dialog')) return;
    const mod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (mod && key === 'z' && editable) {
      e.preventDefault();
      if (e.shiftKey) undoManager?.redo();
      else undoManager?.undo();
      return;
    }
    if (mod && key === 'y' && editable) {
      e.preventDefault();
      undoManager?.redo();
      return;
    }
    // The rest act on steps (selected ones, or the one being edited from the step list), never on
    // text being typed.
    if (t.closest?.('input:not([type=checkbox]), textarea, select, [contenteditable]')) return;
    if (selected.size === 0 && !t.closest?.('.edit-nav')) return;
    const nodes = targets();
    if (!nodes.length) return;
    if (mod && key === 'c') {
      e.preventDefault();
      copy(defsOf(nodes));
    } else if (mod && key === 'v' && editable) {
      e.preventDefault();
      paste(nodes.at(-1)!.id);
    } else if (mod && key === 'd' && editable) {
      e.preventDefault();
      duplicate(nodes);
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && editable) {
      e.preventDefault();
      remove(nodes);
    } else if (e.key === 'Escape' && selected.size) {
      clearSelection();
    }
  }

  // ---- Step actions: the toolbar over the step list (wide), each card's menu (phones) -------

  function report(error: string | null) {
    if (error) toast(error, 'error');
  }

  /** Phones: the actions on one card's ⋯ menu. */
  function menuFor(n: OutlineNode, parent: OutlineNode | null, index: number): MenuItem[] {
    const copyItem = { label: 'Copy', onselect: () => copy(defsOf([n])) };
    const selectItem = { label: selected.has(n.id) ? 'Deselect' : 'Select', onselect: () => select(n.id, !selected.has(n.id)) };
    if (!editable) return [copyItem, selectItem];
    const isStep = parent === null;
    return [
      { label: 'Add substep', hidden: !isStep, onselect: () => addAndFocus(n.id) },
      { label: isStep ? 'Insert step below' : 'Insert substep below', onselect: () => addAndFocus(parent?.id ?? null, index + 1) },
      { label: 'Duplicate', onselect: () => duplicate([n]) },
      copyItem,
      { label: 'Paste below', onselect: () => paste(n.id) },
      { label: 'Import steps below…', onselect: () => openImport(n.id) },
      { label: 'Make substep', hidden: !isStep, onselect: () => report(structural(() => demote(conn.doc, n.id))) },
      { label: 'Make step', hidden: isStep, onselect: () => report(structural(() => promote(conn.doc, n.id))) },
      selectItem,
      { label: 'Delete', danger: true, onselect: () => remove([n]) },
    ];
  }

  /**
   * Wide screens: everything done to steps, on the ⋯ of the selected row in the step list. It acts
   * on the selected steps when there are any, or else on that row's step.
   */
  const rowActions = $derived.by((): MenuItem[] => {
    const many = selected.size > 1;
    const what = many ? ` ${selected.size} steps` : '';
    const one = selected.size === 0 && current ? current : null;
    const copyItem = { label: `Copy${what}`, onselect: () => copy(defsOf(targets())) };
    const selectItems: MenuItem[] = [
      { label: 'Select', hidden: selectMode || selected.size > 0, onselect: () => ((selectMode = true), currentId && select(currentId, true)) },
      { label: 'Select all', onselect: () => (selected = new Set(allNodes().map((n) => n.id))) },
      { label: 'Clear selection', hidden: !selectMode && selected.size === 0, onselect: clearSelection },
    ];
    if (!editable) return [copyItem, ...selectItems];
    return [
      { label: 'Add step below', onselect: addStep },
      { label: one?.parent ? 'Add substep below' : 'Add substep', onselect: addSubstep },
      { label: `Duplicate${what}`, onselect: () => duplicate(targets()) },
      copyItem,
      { label: 'Paste below', onselect: () => paste(targets().at(-1)?.id ?? null) },
      { label: 'Import steps below…', onselect: () => openImport(targets().at(-1)?.id ?? null) },
      { label: 'Make substep', hidden: !one || one.parent !== null, onselect: () => report(structural(() => demote(conn.doc, one!.node.id))) },
      { label: 'Make step', hidden: !one || one.parent === null, onselect: () => report(structural(() => promote(conn.doc, one!.node.id))) },
      ...selectItems,
      { label: `Delete${what}`, danger: true, onselect: () => remove(targets()) },
    ];
  });

  // ---- Drag and drop (EDIT-03): pointer events, so touch and mouse behave the same -----------

  let root: HTMLElement | undefined = $state();
  let list: HTMLElement | undefined = $state();
  let navEl: HTMLElement | undefined = $state();
  let navList: HTMLElement | undefined = $state();

  function drag(e: PointerEvent, handle: HTMLElement, container: HTMLElement, id: string, scroller: HTMLElement | null, at?: number) {
    startSort({
      event: e,
      handle,
      container,
      group: 'nodes',
      id,
      scroller,
      at,
      ondrop: (t) => {
        report(structural(() => moveNode(conn.doc, id, t.parent, t.index)));
        // A substep dropped on a collapsed step shows where it went.
        if (t.parent) setNavOpen(t.parent, true);
      },
    });
  }

  function onPointerDown(e: PointerEvent) {
    const handle = (e.target as HTMLElement).closest<HTMLElement>('[data-drag]');
    if (!handle || !editable || !list || e.button !== 0) return;
    e.preventDefault();
    drag(e, handle, list, handle.dataset.drag!, null);
  }

  // In the step list a mouse can drag a row from anywhere on it, once it has moved a few pixels
  // (so a click still just opens the step); touch uses the grip, so the list still scrolls.
  let pending: { e: PointerEvent; row: HTMLElement } | null = null;
  let draggedAt = 0;

  function onNavDown(e: PointerEvent) {
    if (!editable || !navList || e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest('input, .row-caret, .menu')) return;
    const row = target.closest<HTMLElement>('[data-row]');
    if (!row) return;
    if (target.closest('[data-drag]')) {
      e.preventDefault();
      draggedAt = Infinity;
      drag(e, row, navList, row.dataset.row!, navEl ?? null);
    } else if (e.pointerType === 'mouse') {
      pending = { e, row };
    }
  }

  function onNavMove(e: PointerEvent) {
    if (!pending || e.pointerId !== pending.e.pointerId || Math.abs(e.clientY - pending.e.clientY) < 5) return;
    const { e: down, row } = pending;
    pending = null;
    draggedAt = Infinity;
    drag(down, row, navList!, row.dataset.row!, navEl ?? null, e.clientY);
  }

  function onNavUp() {
    pending = null;
    if (draggedAt === Infinity) draggedAt = performance.now();
  }

  /** Click a row to edit it; Ctrl/⌘-click to add it to the selection, Shift-click for a range. */
  function clickRow(e: MouseEvent, id: string) {
    // The click that ends a drag isn't a click on the row.
    if (performance.now() - draggedAt < 400) return;
    if (e.ctrlKey || e.metaKey) {
      if (selected.size === 0 && currentId && currentId !== id) select(currentId, true);
      select(id, !selected.has(id));
      return;
    }
    if (e.shiftKey && currentId) {
      const a = navVisible.findIndex((f) => f.node.id === currentId);
      const b = navVisible.findIndex((f) => f.node.id === id);
      if (a >= 0 && b >= 0) selected = new Set(navVisible.slice(Math.min(a, b), Math.max(a, b) + 1).map((f) => f.node.id));
      return;
    }
    if (selected.size && !selectMode) selected = new Set();
    show(id);
  }

  async function focusRow(id: string) {
    await tick();
    navList?.querySelector<HTMLElement>(`[data-row="${id}"] .edit-link`)?.focus();
  }

  async function onNavKey(e: KeyboardEvent) {
    if (!(e.target as HTMLElement).closest('.edit-link') || !current) return;
    // Alt + up/down moves the step, for when dragging isn't an option.
    if (e.altKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown') && editable) {
      e.preventDefault();
      nudge(current.node.id, e.key === 'ArrowUp' ? -1 : 1);
      focusRow(current.node.id);
      return;
    }
    // Right and left open and close a step's substeps, as in a file tree.
    if ((e.key === 'ArrowRight' || e.key === 'ArrowLeft') && !current.parent && current.node.children.length) {
      e.preventDefault();
      setNavOpen(current.node.id, e.key === 'ArrowRight');
      return;
    }
    const step = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    const at = navVisible.findIndex((f) => f.node.id === currentId);
    const next = navVisible[at + step];
    if (!step || !next) return;
    e.preventDefault();
    show(next.node.id);
    focusRow(next.node.id);
  }

  // ---- Paste (EDIT-19/20) -------------------------------------------------------------------

  let pasteOpen = $state(false);
  let pasteTarget = $state<InsertTarget>({ parent: null, index: 0 });

  function insert(nodes: NodeDef[], target: InsertTarget) {
    const created: string[] = [];
    const error = structural(() => insertNodes(conn.doc, nodes, target, created));
    if (error) toast(error, 'error');
    else {
      toast(`Pasted ${nodes.length} step${nodes.length === 1 ? '' : 's'}`);
      show(created[0]);
      // EDIT-18: images travel with the steps.
      const shas = new Set(nodes.flatMap((n) => [n, ...n.children]).flatMap((n) => n.images.map((i) => i.sha256)));
      for (const sha of shas) {
        fetch(`/api/images/${sha}/refs`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ procedure_id: procedureId }) });
      }
    }
  }

  // A picture on the clipboard goes into the step being edited: that's what someone tapping Paste
  // with a screenshot copied expects (add-images-to-a-step.md).
  async function pasteImages(files: File[]) {
    const at = current;
    if (!at) {
      toast('Add a step first, then paste the picture into it.', 'info');
      return;
    }
    const title = (at.node.map.get('title') as Y.Text | undefined)?.toString().trim();
    const n = await insertImages({ doc: conn.doc, nodeId: at.node.id, procedureId, files, fallbackAlt: title || `Step ${at.number}` });
    if (n) toast(`Added ${n === 1 ? 'the picture' : `${n} pictures`} to step ${at.number}`);
  }

  export async function paste(afterNodeId: string | null = null) {
    pasteTarget = targetAfter(conn.doc, afterNodeId);
    try {
      const items = await navigator.clipboard.read();
      const pictures: File[] = [];
      for (const item of items) {
        const type = item.types.find((t) => t.startsWith('image/'));
        if (type) pictures.push(new File([await item.getType(type)], 'image', { type }));
      }
      const nodes = await readClipboardNodes(items);
      if (nodes) return insert(nodes, pasteTarget);
      if (pictures.length) return pasteImages(pictures);
    } catch {
      // No clipboard permission (common on phones): fall back to a paste box.
    }
    pasteOpen = true;
  }

  function onPasteEvent(e: ClipboardEvent) {
    e.preventDefault();
    const nodes = nodesFromHtml(e.clipboardData?.getData('text/html') ?? '');
    const pictures = imageFiles(e.clipboardData?.files);
    if (!nodes && pictures.length) {
      pasteOpen = false;
      pasteImages(pictures);
      return;
    }
    if (!nodes) {
      toast('Nothing to paste here: copy steps (Copy in the step menu) or a picture first.', 'error');
      return;
    }
    pasteOpen = false;
    insert(nodes, pasteTarget);
  }

  // ---- Import from another procedure (EDIT-18) ----------------------------------------------

  let importOpen = $state(false);
  let importQuery = $state('');
  let importResults = $state<ListItem[]>([]);
  let importProcedure = $state<{ id: string; title: string; revisions: RevisionSummary[] } | null>(null);
  let importContent = $state<RevisionContent | null>(null);
  let importSelected = $state(new Set<string>());
  let importRevisionId = $state('');
  let importAfter = $state<string | null>(null);
  let importTimer: ReturnType<typeof setTimeout> | null = null;

  /** EDIT-18: import below `afterNodeId`, or at the end. */
  export function openImport(afterNodeId: string | null = null) {
    importOpen = true;
    importAfter = afterNodeId;
    importProcedure = null;
    importContent = null;
    importSelected = new Set();
    searchImport();
  }

  async function searchImport() {
    const found = (await feedback.attempt(() => library.search(importQuery))) ?? [];
    importResults = found.filter((p) => p.id !== procedureId);
  }

  function onImportQuery() {
    if (importTimer) clearTimeout(importTimer);
    importTimer = setTimeout(searchImport, 250);
  }

  async function chooseProcedure(id: string) {
    const p = await feedback.attempt(() => library.procedure(id));
    if (!p) return;
    importProcedure = { id: p.id, title: p.title, revisions: p.revisions.filter((r) => !r.inactive) };
    const latest = [...importProcedure.revisions].reverse().find((r) => r.state === 'locked') ?? importProcedure.revisions.at(-1);
    if (latest) chooseRevision(latest.id);
  }

  async function chooseRevision(id: string) {
    importRevisionId = id;
    const r = await feedback.attempt(() => revisionApi.get(id));
    importContent = r?.content ?? null;
    importSelected = new Set();
  }

  function doImport() {
    if (!importContent) return;
    const picked: NodeDef[] = [];
    for (const s of importContent.steps) {
      if (importSelected.has(s.id)) picked.push(s);
      else picked.push(...s.children.filter((c) => importSelected.has(c.id)).map((c) => ({ ...c, children: [] })));
    }
    if (!picked.length) return;
    // Imported substeps arrive as steps (EDIT-20), below the chosen step or at the end.
    insert(picked, importAfter ? targetAfter(conn.doc, importAfter) : { parent: null, index: steps.length });
    importOpen = false;
  }

  // ---- Version history (EDIT-17) ------------------------------------------------------------

  let historyOpen = $state(false);
  let snapshots = $state<Snapshot[] | null>(null);
  let previewing = $state<{ snap: Snapshot; content: RevisionContent } | null>(null);

  export async function openHistory() {
    historyOpen = true;
    previewing = null;
    snapshots = (await feedback.attempt(() => revisionApi.snapshots(revisionId))) ?? [];
  }

  async function preview(s: Snapshot) {
    const content = await feedback.attempt(() => revisionApi.snapshot(revisionId, s.id));
    if (content) previewing = { snap: s, content };
  }

  async function restore() {
    if (!previewing) return;
    const ok = await confirmAction({
      title: 'Restore this version?',
      message: `The draft will be replaced with the version from ${formatTime(previewing.snap.created_ms)}. This is saved as a new change, so the current version stays in history.`,
      confirmLabel: 'Restore',
    });
    if (!ok) return;
    replaceContent(conn.doc, previewing.content);
    historyOpen = false;
    toast('Version restored');
  }

  const reasonLabel: Record<string, string> = { session: 'Editing session', locked: 'Locked' };
</script>

<!-- A picture dropped beside a step mustn't make the browser open it and leave the editor. -->
<svelte:window
  onkeydown={onKey}
  onpaste={(e) => {
    // A picture pasted with nothing focused goes into the step on screen (a step card takes its own).
    if (e.defaultPrevented || !editable || !root?.isConnected || root.closest('[hidden]')) return;
    const t = e.target as HTMLElement;
    if (t.closest?.('dialog, input, textarea, [contenteditable]')) return;
    const pictures = imageFiles(e.clipboardData?.files);
    if (!pictures.length) return;
    e.preventDefault();
    pasteImages(pictures);
  }}
  ondragover={(e) => {
    if (e.dataTransfer && Array.from(e.dataTransfer.types).includes('Files')) e.preventDefault();
  }}
  ondrop={(e) => {
    if (!e.dataTransfer || !Array.from(e.dataTransfer.types).includes('Files')) return;
    e.preventDefault();
    if (editable) feedback.toast('Drop pictures onto a step to add them there.', 'info');
  }}
/>

<div class="editor-root" bind:this={root}>
<MakePanel doc={conn.doc} {make} {editable} />
{#if !editable}
  <div class="banner" role="status">
    {#if status.status === 'offline'}
      You're offline. Drafts can only be edited online, so this is read-only until you reconnect.
    {:else if status.status === 'connecting'}
      Connecting…
    {:else if status.status === 'locked'}
      This revision was just locked and can no longer be edited.
    {:else if status.inactive}
      This draft is inactive, so it can't be edited.
    {:else if status.role === 'viewer'}
      You can view this draft. Ask the owner for edit access to change it.
    {/if}
  </div>
{/if}
{#if status.error}<p class="banner banner-error" role="alert">{status.error}</p>{/if}

{#if status.peers.length}
  <div class="row wrap small" aria-label="Also here">
    <span class="muted">Also here:</span>
    {#each status.peers as p (p.key)}<span class="peer-chip" style={`--peer:${p.color}`}>{p.name}</span>{/each}
  </div>
{/if}

{#if selected.size > 0 && !media.wide}
  <div class="selection-bar" role="toolbar" aria-label="Selected steps">
    <span class="grow">{selected.size} selected</span>
    <button class="button" onclick={() => (selected = new Set(allNodes().map((n) => n.id)))}>Select all</button>
    <button class="button" onclick={() => copy(defsOf(targets()))}>Copy</button>
    {#if editable}
      <button class="button" onclick={() => duplicate(targets())}>Duplicate</button>
      <button class="button danger" onclick={() => remove(targets())}>Delete</button>
    {/if}
    <button class="button" onclick={clearSelection}>Clear</button>
  </div>
{/if}

{#snippet undoRedo()}
  <button class="button" disabled={!canUndo} onclick={() => undoManager?.undo()} title="Undo (Ctrl+Z)" aria-label="Undo">↶ <span class="hide-narrow">Undo</span></button>
  <button class="button" disabled={!canRedo} onclick={() => undoManager?.redo()} title="Redo (Ctrl+Shift+Z)" aria-label="Redo">↷ <span class="hide-narrow">Redo</span></button>
{/snippet}

{#snippet navRow(n: OutlineNode, number: string, parent: string, kind: 'step' | 'sub')}
  {@const title = titleOf(n)}
  <li
    class="edit-row"
    class:substep={kind === 'sub'}
    class:current={n.id === currentId}
    class:holds-current={kind === 'step' && current?.parent?.id === n.id && !navOpen.has(n.id)}
    class:is-selected={selected.has(n.id)}
    data-row={n.id}
    data-sort-group="nodes"
    data-sort-kind={kind}
    data-sort-id={n.id}
    data-sort-parent={parent}
  >
    {#if editable}<span class="row-grip" data-drag={n.id} title="Drag to reorder (or Alt + ↑ ↓)" aria-hidden="true">⠿</span>{/if}
    {#if kind === 'step'}
      {#if n.children.length}
        {@const open = navOpen.has(n.id)}
        <button
          class="row-caret"
          aria-expanded={open}
          aria-label={`${open ? 'Hide' : 'Show'} the ${n.children.length} substep${n.children.length === 1 ? '' : 's'} of ${number}`}
          onclick={() => setNavOpen(n.id, !open)}
          ><svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"
            ><path d="M6 3.5 10.5 8 6 12.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg
          ></button
        >
      {:else}
        <span class="row-caret" aria-hidden="true"></span>
      {/if}
    {/if}
    {#if selectMode || selected.size > 0}
      <input type="checkbox" class="row-check" checked={selected.has(n.id)} onchange={(e) => select(n.id, (e.currentTarget as HTMLInputElement).checked)} aria-label={`Select ${number}`} />
    {/if}
    <button class="edit-link" onclick={(e) => clickRow(e, n.id)} aria-current={n.id === currentId ? 'step' : undefined}>
      <span class="num">{number}</span>
      <span class="grow edit-link-title" class:muted={!title}>{title || 'Untitled'}</span>
      {#if pastFor(n.id).length}
        {@const k = pastFor(n.id).length}
        <span class="past-count" role="img" aria-label={`${k} comment${k === 1 ? '' : 's'} from past runs`} title={`${k} comment${k === 1 ? '' : 's'} from past runs`}
          ><svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true"
            ><path d="M3 3h10a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H7l-3 2.5V11H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1Z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" /></svg
          >{k}</span
        >
      {/if}
      {#each status.peers.filter((p) => p.node === n.id) as p (p.key)}
        <span class="peer-dot" style={`--peer:${p.color}`} title={`${p.name} is editing this`} role="img" aria-label={`${p.name} is editing this`}>{p.name.slice(0, 1)}</span>
      {/each}
    </button>
    <!-- Every row keeps room for ⋯, so titles don't rewrap when a row is selected. -->
    {#if n.id === currentId}
      <Menu items={rowActions} label={selected.size > 1 ? `Actions for the ${selected.size} selected steps` : `Actions for ${number}`} />
    {:else}
      <span class="row-menu-space" aria-hidden="true"></span>
    {/if}
  </li>
{/snippet}

{#if media.wide}
  <!-- One frame around the step list and the step, with Undo and Redo in its bottom-right corner,
       so they plainly cover both. -->
  <div class="workspace">
  <div class="run-layout edit-layout">
    <!-- Its height stops at the window's bottom, less the frame's toolbar and the frame's and page's
         bottom margins, so it scrolls on its own. -->
    <nav class="step-nav card edit-nav" aria-label="Steps" bind:this={navEl} use:fitToViewport={() => (editable ? 90 : 44)}>
      <!-- Delegated from the row buttons inside (drag, arrow keys); the rows are the controls. -->
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <ol class="step-nav-list" bind:this={navList} onpointerdown={onNavDown} onpointermove={onNavMove} onpointerup={onNavUp} onpointercancel={onNavUp} onkeydown={onNavKey}>
        {#each steps as step, si (step.id)}
          {@render navRow(step, `${si + 1}`, step.id, 'step')}
          {#if navOpen.has(step.id)}
            {#each step.children as c, ci (c.id)}
              {@render navRow(c, `${si + 1}.${ci + 1}`, step.id, 'sub')}
            {/each}
          {/if}
        {/each}
      </ol>
      {#if status.synced && steps.length === 0}<p class="muted small edit-nav-empty">No steps yet.</p>{/if}
      {#if editable}<button class="button add-step-nav" onclick={() => addAndFocus(null)}>+ Add step</button>{/if}
    </nav>

    <div class="node-column stack">
      {#if current}
        {@const cur = current}
        {#key cur.node.id}
          <NodeCard
            doc={conn.doc}
            node={cur.node}
            number={cur.number}
            depth={cur.parent ? 1 : 0}
            {editable}
            {version}
            peers={status.peers}
            {procedureId}
            selected={false}
            expanded
            panel
            ontoggle={() => {}}
            menu={[]}
            onselect={() => {}}
            onpresence={(n) => conn.setPresence(n)}
          />
        {/key}
        <div class="row edit-pager">
          <button class="button" disabled={currentIndex <= 0} onclick={() => show(flat[currentIndex - 1]?.node.id)}>← Previous</button>
          <span class="grow"></span>
          <button class="button" disabled={currentIndex >= flat.length - 1} onclick={() => show(flat[currentIndex + 1]?.node.id)}>Next →</button>
        </div>
      {:else if status.synced}
        <p class="card empty muted">No steps yet. {editable ? 'Use + Add step to write the first one.' : ''}</p>
      {/if}
    </div>
  </div>
  {#if editable}
    <div class="workspace-bar" role="toolbar" aria-label="Editing">
      {@render undoRedo()}
    </div>
  {/if}
  </div>
{:else}
  <div class="outline" class:selecting={selected.size > 0} bind:this={list} onpointerdown={onPointerDown} role="list">
    {#if status.synced && steps.length === 0}
      <p class="card empty muted">No steps yet. {editable ? 'Add the first step below.' : ''}</p>
    {/if}
    {#each steps as step, si (step.id)}
      <div role="listitem" class="step-group">
        <div data-sort-group="nodes" data-sort-kind="step" data-sort-id={step.id} data-sort-parent={step.id}>
          <NodeCard
            doc={conn.doc}
            node={step}
            number={`${si + 1}`}
            depth={0}
            {editable}
            {version}
            peers={status.peers}
            {procedureId}
            selected={selected.has(step.id)}
            expanded={isOpen(step.id)}
            ontoggle={() => toggle(step.id)}
            onnudge={(d) => nudge(step.id, d)}
            menu={menuFor(step, null, si)}
            onselect={(on) => select(step.id, on)}
            onpresence={(n) => conn.setPresence(n)}
          />
        </div>
        {#each step.children as child, ci (child.id)}
          <div data-sort-group="nodes" data-sort-kind="sub" data-sort-id={child.id} data-sort-parent={step.id}>
            <NodeCard
              doc={conn.doc}
              node={child}
              number={`${si + 1}.${ci + 1}`}
              depth={1}
              {editable}
              {version}
              peers={status.peers}
              {procedureId}
              selected={selected.has(child.id)}
              expanded={isOpen(child.id)}
              ontoggle={() => toggle(child.id)}
              onnudge={(d) => nudge(child.id, d)}
              menu={menuFor(child, step, ci)}
              onselect={(on) => select(child.id, on)}
              onpresence={(n) => conn.setPresence(n)}
            />
          </div>
        {/each}
        {#if editable}
          <button
            class="button add-substep"
            data-sort-group="nodes"
            data-sort-kind="tail"
            data-sort-id={`${step.id}:tail`}
            data-sort-parent={step.id}
            onclick={() => addAndFocus(step.id)}>+ Substep in {si + 1}</button
          >
        {/if}
      </div>
    {/each}
  </div>
  {#if editable}
    <!-- Docked at the bottom of the screen while the steps scroll, so Undo is always in reach. -->
    <div class="row editor-tools">
      <button class="button primary" onclick={() => addAndFocus(null)}>+ Add step</button>
      <button class="button" onclick={() => paste(steps.at(-1)?.id ?? null)} title="Paste copied steps, or a picture into the step being edited">Paste</button>
      <span class="grow"></span>
      {@render undoRedo()}
    </div>
  {/if}
{/if}
</div>

<Dialog bind:open={pasteOpen} title="Paste steps">
  <p>Paste the steps you copied: press Ctrl+V (⌘V on Mac), or long-press the box and choose Paste.</p>
  <textarea class="paste-box" rows="3" placeholder="Paste here" onpaste={onPasteEvent} aria-label="Paste copied steps or a picture here"></textarea>
</Dialog>

<Dialog bind:open={importOpen} title="Import steps">
  {#if !importProcedure}
    <form
      class="row"
      onsubmit={(e) => {
        e.preventDefault();
        searchImport();
      }}
    >
      <label class="grow"><span class="sr-only">Search procedures</span><input type="search" bind:value={importQuery} oninput={onImportQuery} placeholder="Search procedures" /></label>
      <button class="button">Search</button>
    </form>
    <ul class="list picker">
      {#each importResults as p (p.id)}
        <li><button class="button wide" onclick={() => chooseProcedure(p.id)}>📄 {p.name}</button></li>
      {:else}
        <li class="muted small">No procedures found.</li>
      {/each}
    </ul>
  {:else}
    <div class="row wrap">
      <button class="link" onclick={() => (importProcedure = null)}>← Procedures</button>
      <strong class="grow">{importProcedure.title}</strong>
      <label>
        <span class="sr-only">Revision</span>
        <select value={importRevisionId} onchange={(e) => chooseRevision((e.currentTarget as HTMLSelectElement).value)}>
          {#each [...importProcedure.revisions].reverse() as r (r.id)}<option value={r.id}>Rev {r.letter} {r.state === 'draft' ? '(draft)' : ''}</option>{/each}
        </select>
      </label>
    </div>
    {#if importContent}
      <p class="muted small">Pick steps or substeps to copy into this draft. They’re added {importAfter ? 'below the step you chose' : 'at the end'}; copied substeps become steps.</p>
      <RevisionView content={importContent} selectable bind:selected={importSelected} />
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (importOpen = false)}>Cancel</button>
        <button class="button primary" disabled={importSelected.size === 0} onclick={doImport}>
          {importSelected.size ? `Import ${importSelected.size} step${importSelected.size === 1 ? '' : 's'}` : 'Pick steps to import'}
        </button>
      </div>
    {/if}
  {/if}
</Dialog>

<Dialog bind:open={historyOpen} title="Version history">
  {#if previewing}
    <div class="row wrap">
      <button class="link" onclick={() => (previewing = null)}>← All versions</button>
      <span class="grow muted small">{formatTime(previewing.snap.created_ms)} · {previewing.snap.user_name || 'System'}</span>
      {#if editable}<button class="button primary" onclick={restore}>Restore this version</button>{/if}
    </div>
    <RevisionView content={previewing.content} />
  {:else if snapshots === null}
    <p class="muted">Loading…</p>
  {:else}
    <ul class="list">
      {#each snapshots as s (s.id)}
        <li><button class="button wide" onclick={() => preview(s)}>{formatTime(s.created_ms)} · {s.user_name || 'System'} · {reasonLabel[s.reason] ?? s.reason}</button></li>
      {:else}
        <li class="muted">No saved versions yet. A version is saved at the end of each editing session.</li>
      {/each}
    </ul>
  {/if}
</Dialog>
