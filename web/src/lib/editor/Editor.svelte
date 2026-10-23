<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type * as Y from 'yjs';
  import { library, type ListItem, type RevisionSummary } from '../api';
  import Dialog from '../components/Dialog.svelte';
  import type { MenuItem } from '../components/Menu.svelte';
  import RevisionView from '../components/RevisionView.svelte';
  import { formatTime } from '../time';
  import { confirmAction, feedback, toast } from '../ui/feedback.svelte';
  import { copyNodes, nodesFromHtml, readClipboardNodes } from './clipboard';
  import type { DraftConnection, DraftState } from './connection';
  import type { NodeDef, RevisionContent } from './content';
  import {
    addNode,
    deleteNodes,
    demote,
    insertNodes,
    moveNode,
    nodesOf,
    outline,
    promote,
    readNode,
    replaceContent,
    targetAfter,
    type InsertTarget,
    type OutlineNode,
  } from './doc';
  import NodeCard from './NodeCard.svelte';
  import { revisionApi, type Snapshot } from './revisions';
  import { createUndoManager, provideUndo, useUndoable } from './undo';

  let { conn, procedureId, revisionId }: { conn: DraftConnection; procedureId: string; revisionId: string } = $props();

  let steps = $state<OutlineNode[]>([]);
  let version = $state(0);
  let status = $state<DraftState>({ status: 'connecting', synced: false, role: null, inactive: false, key: null, peers: [], error: null });
  let selected = $state(new Set<string>());
  const editable = $derived(status.status === 'online' && status.synced && !status.inactive && (status.role === 'editor' || status.role === 'owner'));

  // ---- Undo / redo of this person's own changes ---------------------------------------------

  let undoManager = $state<Y.UndoManager | null>(null);
  let canUndo = $state(false);
  let canRedo = $state(false);
  provideUndo(() => undoManager);
  const undoable = useUndoable();

  $effect(() => {
    const m = createUndoManager(nodesOf(conn.doc));
    const update = () => {
      canUndo = m.undoStack.length > 0;
      canRedo = m.redoStack.length > 0;
    };
    m.on('stack-item-added', update);
    m.on('stack-item-popped', update);
    m.on('stack-cleared', update);
    undoManager = m;
    return () => {
      m.destroy();
      undoManager = null;
    };
  });

  // ---- Collapsed steps, remembered for this revision in this tab ----------------------------

  const collapseKey = $derived(`procedures.collapsed.${revisionId}`);
  let collapsed = $state(new Set<string>());
  $effect(() => {
    try {
      collapsed = new Set(JSON.parse(sessionStorage.getItem(collapseKey) ?? '[]'));
    } catch {
      collapsed = new Set();
    }
  });

  function setCollapsed(next: Set<string>) {
    collapsed = next;
    try {
      sessionStorage.setItem(collapseKey, JSON.stringify([...next]));
    } catch {
      // ignore
    }
  }

  function toggle(id: string) {
    const next = new Set(collapsed);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setCollapsed(next);
  }

  export const collapseAll = () => setCollapsed(new Set(steps.flatMap((s) => [s.id, ...s.children.map((c) => c.id)])));
  export const expandAll = () => setCollapsed(new Set());

  /** Add a step or substep and put the cursor in its title. */
  async function addAndFocus(parent: string | null, index?: number) {
    const id = addNode(conn.doc, parent, index);
    if (parent && collapsed.has(parent)) toggle(parent);
    await tick();
    const field = document.querySelector<HTMLElement>(`[data-node-id="${id}"] .node-head :is(input:not([type=checkbox]), textarea)`);
    field?.scrollIntoView({ block: 'center', behavior: 'smooth' });
    field?.focus({ preventScroll: true });
  }

  $effect(() => {
    const c = conn;
    const refresh = () => {
      steps = outline(c.doc);
      version++;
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

  // ---- Selection, copy, delete (EDIT-19) ----------------------------------------------------

  function select(id: string, on: boolean) {
    const next = new Set(selected);
    if (on) next.add(id);
    else next.delete(id);
    selected = next;
  }

  /** Selected nodes as content; a selected step brings its substeps, so don't repeat them. */
  function selectedNodes(): NodeDef[] {
    const out: NodeDef[] = [];
    for (const s of steps) {
      if (selected.has(s.id)) out.push(readNode(s));
      else for (const c of s.children) if (selected.has(c.id)) out.push(readNode(c));
    }
    return out;
  }

  async function copy(nodes: NodeDef[]) {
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
    const ids = nodes.map((n) => n.id);
    const label = nodes.length === 1 ? 'Step deleted' : `${nodes.length} steps deleted`;
    if (nodes.some(hasContent)) undoable(label, () => deleteNodes(conn.doc, ids));
    else deleteNodes(conn.doc, ids);
    selected = new Set();
  }

  const allNodes = () => steps.flatMap((s) => [s, ...s.children]);

  // ---- Keyboard: undo/redo anywhere in the editor; copy/paste/delete for selected steps ------

  function onKey(e: KeyboardEvent) {
    if (!editable && !(e.ctrlKey || e.metaKey)) return;
    const t = e.target as HTMLElement;
    if (t.closest('dialog')) return;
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
    // The rest act on selected steps, not on text being edited.
    if (selected.size === 0 || t.closest('input:not([type=checkbox]), textarea, select, [contenteditable]')) return;
    if (mod && key === 'c') {
      e.preventDefault();
      copy(selectedNodes());
    } else if (mod && key === 'v' && editable) {
      e.preventDefault();
      paste(allNodes().filter((n) => selected.has(n.id)).at(-1)?.id ?? null);
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && editable) {
      e.preventDefault();
      remove(allNodes().filter((n) => selected.has(n.id)));
    } else if (e.key === 'Escape') {
      selected = new Set();
    }
  }

  // ---- Per-node menu ------------------------------------------------------------------------

  function report(error: string | null) {
    if (error) toast(error, 'error');
  }

  function menuFor(n: OutlineNode, parent: OutlineNode | null, index: number, count: number): MenuItem[] {
    const copyItem = { label: 'Copy', onselect: () => copy([readNode(n)]) };
    const selectItem = { label: selected.has(n.id) ? 'Deselect' : 'Select', onselect: () => select(n.id, !selected.has(n.id)) };
    if (!editable) return [copyItem, selectItem];
    const isStep = parent === null;
    return [
      { label: 'Add substep', hidden: !isStep, onselect: () => addAndFocus(n.id) },
      { label: isStep ? 'Insert step below' : 'Insert substep below', onselect: () => addAndFocus(parent?.id ?? null, index + 1) },
      { label: 'Paste below', onselect: () => paste(n.id) },
      { label: 'Import steps below…', onselect: () => openImport(n.id) },
      { label: 'Move up', disabled: index === 0, onselect: () => report(moveNode(conn.doc, n.id, parent?.id ?? null, index - 1)) },
      { label: 'Move down', disabled: index === count - 1, onselect: () => report(moveNode(conn.doc, n.id, parent?.id ?? null, index + 1)) },
      { label: 'Make substep', hidden: !isStep, onselect: () => report(demote(conn.doc, n.id)) },
      { label: 'Make step', hidden: isStep, onselect: () => report(promote(conn.doc, n.id)) },
      copyItem,
      selectItem,
      { label: 'Delete', danger: true, onselect: () => remove([n]) },
    ];
  }

  // ---- Drag and drop (EDIT-03): pointer events, so touch and mouse behave the same -----------

  let drag = $state<{ id: string; isStep: boolean; pointer: number } | null>(null);
  let drop = $state<{ id: string; after: boolean } | null>(null);
  let list: HTMLElement | undefined = $state();

  function onPointerDown(e: PointerEvent) {
    const handle = (e.target as HTMLElement).closest<HTMLElement>('[data-drag]');
    if (!handle || !editable) return;
    const id = handle.dataset.drag!;
    e.preventDefault();
    handle.setPointerCapture(e.pointerId);
    drag = { id, isStep: steps.some((s) => s.id === id), pointer: e.pointerId };
  }

  function onPointerMove(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer) return;
    const cards = Array.from(list?.querySelectorAll<HTMLElement>('[data-node-id]') ?? []).filter((c) => {
      const depth = c.dataset.depth;
      return c.dataset.nodeId !== drag!.id && (drag!.isStep ? depth === '0' : true);
    });
    let best: { id: string; after: boolean } | null = null;
    for (const c of cards) {
      const r = c.getBoundingClientRect();
      if (e.clientY >= r.top && e.clientY <= r.bottom) {
        best = { id: c.dataset.nodeId!, after: e.clientY > r.top + r.height / 2 };
        break;
      }
    }
    if (best) drop = best;
    // Scroll while dragging near the edges.
    if (e.clientY < 80) scrollBy(0, -12);
    else if (e.clientY > innerHeight - 80) scrollBy(0, 12);
  }

  function onPointerUp(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer) return;
    const d = drag;
    const target = drop;
    drag = null;
    drop = null;
    if (!target) return;
    const stepIndex = steps.findIndex((s) => s.id === target.id);
    if (d.isStep) {
      if (stepIndex >= 0) report(moveNode(conn.doc, d.id, null, stepIndex + (target.after ? 1 : 0) - (steps.findIndex((s) => s.id === d.id) < stepIndex ? 1 : 0)));
      return;
    }
    if (stepIndex >= 0) {
      // A substep dropped on a step joins it as its first substep.
      report(moveNode(conn.doc, d.id, target.id, 0));
      return;
    }
    for (const s of steps) {
      const ci = s.children.findIndex((c) => c.id === target.id);
      if (ci < 0) continue;
      const own = s.children.findIndex((c) => c.id === d.id);
      const index = ci + (target.after ? 1 : 0) - (own >= 0 && own < ci ? 1 : 0);
      report(moveNode(conn.doc, d.id, s.id, index));
      return;
    }
  }

  // ---- Paste (EDIT-19/20) -------------------------------------------------------------------

  let pasteOpen = $state(false);
  let pasteTarget = $state<InsertTarget>({ parent: null, index: 0 });

  function insert(nodes: NodeDef[], target: InsertTarget) {
    const error = insertNodes(conn.doc, nodes, target);
    if (error) toast(error, 'error');
    else {
      toast(`Pasted ${nodes.length} step${nodes.length === 1 ? '' : 's'}`);
      // EDIT-18: images travel with the steps.
      const shas = new Set(nodes.flatMap((n) => [n, ...n.children]).flatMap((n) => n.images.map((i) => i.sha256)));
      for (const sha of shas) {
        fetch(`/api/images/${sha}/refs`, { method: 'POST', credentials: 'same-origin', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ procedure_id: procedureId }) });
      }
    }
  }

  export async function paste(afterNodeId: string | null = null) {
    pasteTarget = targetAfter(conn.doc, afterNodeId);
    try {
      const nodes = await readClipboardNodes();
      if (nodes) return insert(nodes, pasteTarget);
    } catch {
      // No clipboard permission (common on phones): fall back to a paste box.
    }
    pasteOpen = true;
  }

  function onPasteEvent(e: ClipboardEvent) {
    e.preventDefault();
    const nodes = nodesFromHtml(e.clipboardData?.getData('text/html') ?? '');
    if (!nodes) {
      toast('That isn’t copied steps. Use Copy in Procedures first.', 'error');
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

<svelte:window onkeydown={onKey} />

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

{#if selected.size > 0}
  <div class="selection-bar" role="toolbar" aria-label="Selected steps">
    <span class="grow">{selected.size} selected</span>
    <button class="button" onclick={() => (selected = new Set(allNodes().map((n) => n.id)))}>Select all</button>
    <button class="button" onclick={() => copy(selectedNodes())}>Copy</button>
    {#if editable}
      <button
        class="button danger"
        onclick={() =>
          remove(
            steps.flatMap((s) => [s, ...s.children]).filter((n) => selected.has(n.id)),
          )}>Delete</button
      >
    {/if}
    <button class="button" onclick={() => (selected = new Set())}>Clear</button>
  </div>
{/if}

<div class="outline" class:selecting={selected.size > 0} class:dragging={drag !== null} bind:this={list} onpointerdown={onPointerDown} onpointermove={onPointerMove} onpointerup={onPointerUp} onpointercancel={onPointerUp} role="list">
  {#if status.synced && steps.length === 0}
    <p class="card empty muted">No steps yet. {editable ? 'Add the first step below.' : ''}</p>
  {/if}
  {#each steps as step, si (step.id)}
    <div role="listitem" class="step-group" class:drop-before={drop?.id === step.id && !drop.after} class:drop-after={drop?.id === step.id && drop.after}>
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
        expanded={!collapsed.has(step.id)}
        ontoggle={() => toggle(step.id)}
        menu={menuFor(step, null, si, steps.length)}
        onselect={(on) => select(step.id, on)}
        onpresence={(n) => conn.setPresence(n)}
      />
      {#each step.children as child, ci (child.id)}
        <div class:drop-before={drop?.id === child.id && !drop.after} class:drop-after={drop?.id === child.id && drop.after}>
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
            expanded={!collapsed.has(child.id)}
            ontoggle={() => toggle(child.id)}
            menu={menuFor(child, step, ci, step.children.length)}
            onselect={(on) => select(child.id, on)}
            onpresence={(n) => conn.setPresence(n)}
          />
        </div>
      {/each}
      {#if editable}
        <button class="button add-substep" onclick={() => addAndFocus(step.id)}>+ Substep in {si + 1}</button>
      {/if}
    </div>
  {/each}
</div>

{#if editable}
  <div class="row wrap editor-tools">
    <button class="button primary" onclick={() => addAndFocus(null)}>+ Add step</button>
    <button class="button" onclick={() => paste(steps.at(-1)?.id ?? null)}>Paste steps</button>
    <span class="grow"></span>
    <button class="button" disabled={!canUndo} onclick={() => undoManager?.undo()} title="Undo (Ctrl+Z)" aria-label="Undo">↶ <span class="hide-narrow">Undo</span></button>
    <button class="button" disabled={!canRedo} onclick={() => undoManager?.redo()} title="Redo (Ctrl+Shift+Z)" aria-label="Redo">↷ <span class="hide-narrow">Redo</span></button>
  </div>
{/if}

<Dialog bind:open={pasteOpen} title="Paste steps">
  <p>Paste the steps you copied: press Ctrl+V (⌘V on Mac), or long-press the box and choose Paste.</p>
  <textarea class="paste-box" rows="3" placeholder="Paste here" onpaste={onPasteEvent} aria-label="Paste copied steps here"></textarea>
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
