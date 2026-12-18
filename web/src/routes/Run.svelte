<script lang="ts">
  import { onDestroy, tick, untrack } from 'svelte';
  import { library, type ProcedureDetail } from '../lib/api';
  import Breadcrumb from '../lib/components/Breadcrumb.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import ExportDialog from '../lib/components/ExportDialog.svelte';
  import FileDialog from '../lib/components/FileDialog.svelte';
  import ImageViewer from '../lib/components/ImageViewer.svelte';
  import Markdown from '../lib/components/Markdown.svelte';
  import Menu, { type MenuItem } from '../lib/components/Menu.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import PeoplePicker from '../lib/components/PeoplePicker.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import ProgressBar from '../lib/components/ProgressBar.svelte';
  import { checkName, touchesStock, type NodeDef } from '../lib/editor/content';
  import { exportRun, type ExportFormat } from '../lib/exchange';
  import { deviceTimezone } from '../lib/ids';
  import { flatNodes, runsApi, type Issue, type MakePlan, type Remaining } from '../lib/run/api';
  import CompleteMakeDialog from '../lib/run/CompleteMakeDialog.svelte';
  import RunStock from '../lib/run/RunStock.svelte';
  import CancelRunDialog from '../lib/run/CancelRunDialog.svelte';
  import { inventory, itemName, type ItemView } from '../lib/inventory/api';
  import LabelDialog from '../lib/labels/LabelDialog.svelte';
  import type { LabelRecord } from '../lib/labels/layout';
  import CommentThread from '../lib/run/CommentThread.svelte';
  import { RunConnection, type PreviewSetup } from '../lib/run/connection.svelte';
  import { runExtraName, runSerial } from '../lib/run/title';
  import { runNumber } from '../lib/numbers';
  import HistoryDialog from '../lib/run/HistoryDialog.svelte';
  import VerificationInput from '../lib/run/VerificationInput.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { keepOffline } from '../lib/offline/keep.svelte';
  import { session } from '../lib/session.svelte';
  import { formatTime } from '../lib/time';
  import { confirmAction, feedback, toast } from '../lib/ui/feedback.svelte';
  import { fitToViewport } from '../lib/ui/fit';
  import { labelDetail, labelFields, pieceCode, sizeShort } from '../lib/inventory/raw';

  let {
    id,
    preview,
  }: {
    id: string;
    /**
     * Show a draft exactly as a run of it will look, from the draft editor. Everything works as in
     * a real run (the same rules, in the browser), but nothing is saved or sent.
     */
    preview?: PreviewSetup & { onexit: () => void; onrestart: () => void; draft?: boolean };
  } = $props();

  // svelte-ignore state_referenced_locally
  const conn = new RunConnection(id, preview);
  onDestroy(() => conn.destroy());

  const run = $derived(conn.run);
  const summary = $derived(conn.detail?.summary);
  const nodes = $derived(run ? flatNodes(run.content) : []);
  const completed = $derived(!!run?.state.completion);
  // Serial numbers (or lots) given when the run started, so a step can have them written on the part,
  // with what it makes that has no number.
  const reserved = $derived(conn.detail?.reserved ?? []);
  // A run started offline has no numbers yet: only the server gives them out, once per run.
  const awaitingNumbers = $derived(!conn.detail?.reserved && !!run?.content.make?.outputs.length);
  const canAct = $derived(conn.canEdit && !completed);

  // MAKE-06: a run that makes or uses parts shows its build check, and part checks pick from stock.
  const stockRun = $derived(!!run && !preview && touchesStock(run.content));
  let plan = $state<MakePlan | null>(null);
  let planFor = '';
  // MAKE-12: taking stock (or canceling) changes what's still to get: load the plan again.
  let planBump = $state(0);
  $effect(() => {
    if (!stockRun || conn.status !== 'online') return;
    const key = `${id}:${completed}:${planBump}`;
    if (planFor === key) return;
    planFor = key;
    runsApi
      .make(id)
      .then((p) => (plan = p))
      .catch(() => {});
  });
  // LBL-02: one sheet of labels for everything this run made.
  let madeLabels = $state<LabelRecord[]>([]);
  let labelsOpen = $state(false);
  // What it made, each linked (build-parts-with-a-run.md §4). Loaded once the run is complete.
  let madeViews = $state<ItemView[]>([]);
  // RAW-10: the raw pieces left after cutting its blanks, each needing a label with its new size.
  let offcutViews = $state<ItemView[]>([]);
  let labelsTitle = $state('Labels for what this run made');
  let madeFor = '';
  $effect(() => {
    const ws = proc?.workspace?.id;
    const made = run?.state.completion?.make?.made ?? [];
    const offcuts = run?.state.completion?.make?.offcuts ?? [];
    if (!ws || !(made.length || offcuts.length) || madeFor === id) return;
    madeFor = id;
    const api = inventory(ws);
    Promise.all(made.map((m) => api.item(m)))
      .then((v) => (madeViews = v))
      .catch(() => {});
    Promise.all(offcuts.map((m) => api.item(m)))
      .then((v) => (offcutViews = v.filter((x) => x.item.status === 'ok')))
      .catch(() => {});
  });
  // LBL-07: labels for what an open run will make, to put on the part as it's built. Their QR opens
  // the run until it's complete, then the item it made. Unnumbered outputs get their part's label.
  async function labelReserved() {
    const ws = proc?.workspace?.id;
    if (!ws || !reserved.length) return;
    try {
      const api = inventory(ws);
      const cats = await Promise.all(reserved.map((o) => api.part(o.part_id).then((d) => d.summary.category_code ?? null, () => null)));
      madeLabels = reserved.flatMap((o, i): LabelRecord[] => {
        const base = { ipn: o.ipn, name: o.name, category: cats[i] };
        const numbers = o.serials.length ? o.serials : o.lot ? [o.lot] : [];
        if (!numbers.length) return [{ kind: 'part' as const, id: o.part_id, ...base }];
        return numbers.map((n) => ({ kind: 'made' as const, id: `${id}/${o.part_id}/${n}`, code: n, ...base }));
      });
      labelsTitle = 'Labels for what this run makes';
      labelsOpen = true;
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }
  async function labelMade(which: 'made' | 'offcuts' = 'made') {
    const ws = proc?.workspace?.id;
    const ids = (which === 'made' ? run?.state.completion?.make?.made : run?.state.completion?.make?.offcuts) ?? [];
    const have = which === 'made' ? madeViews : offcutViews;
    if (!ws || !ids.length) return;
    try {
      const api = inventory(ws);
      const views = which === 'offcuts' ? have : have.length === ids.length ? have : await Promise.all(ids.map((m) => api.item(m)));
      labelsTitle = which === 'made' ? 'Labels for what this run made' : 'Labels for the pieces left after cutting';
      madeLabels = views.map((v) => ({
        kind: 'item' as const,
        id: v.item.id,
        ipn: v.ipn,
        name: v.part?.name ?? 'Part',
        code: pieceCode(v.item), ...labelFields(v.item, v.filed_code),
        detail: labelDetail(v.item),
      }));
      labelsOpen = true;
    } catch (e) {
      toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }
  const shortages = $derived(!completed && plan ? plan.inputs.filter((i) => i.short !== '0' && Number(i.remaining) > 0) : []);

  // Breadcrumb: where the procedure is (its workspace and category; it may be shared with me instead).
  let proc = $state<ProcedureDetail | null>(null);
  $effect(() => {
    const pid = summary?.procedure_id;
    if (pid && proc?.id !== pid) library.procedure(pid).then((p) => (proc = p)).catch(() => {});
  });

  // ---- Which node is on screen (RUN-10): the URL's ?n=, else the next unresolved one --------

  const statusOf = (nodeId: string) => run?.state.nodes[nodeId]?.status ?? 'unresolved';
  const resolved = (nodeId: string) => statusOf(nodeId) !== 'unresolved';

  // The order work happens in: a step's substeps, then the step itself (it can only be completed
  // once its substeps are resolved), then the next step.
  const workOrder = $derived(run ? run.content.steps.flatMap((s) => [...s.children.map((c) => c.id), s.id]) : []);

  /** The next unresolved node after `fromId` in work order, wrapping around; null when all done. */
  function nextUnresolved(fromId: string | null = null): string | null {
    const start = fromId ? workOrder.indexOf(fromId) + 1 : 0;
    for (let k = 0; k < workOrder.length; k++) {
      const id = workOrder[(start + k) % workOrder.length]!;
      if (!resolved(id)) return id;
    }
    return null;
  }

  const currentId = $derived(router.param('n') ?? nextUnresolved() ?? nodes[0]?.node.id ?? null);
  const index = $derived(nodes.findIndex((n) => n.node.id === currentId));
  const current = $derived(index >= 0 ? nodes[index] : undefined);

  let announce = $state('');

  // ---- The step list beside the work (wide screens) -----------------------------------------
  // A step's substeps show only while that step or one of them is being worked on; others can be
  // opened by hand until you move on.

  const currentTop = $derived(current ? (current.parent?.id ?? current.node.id) : null);
  let navOpen = $state(new Set<string>());
  $effect(() => {
    const top = currentTop;
    untrack(() => (navOpen = new Set(top ? [top] : [])));
  });
  const navVisible = $derived(nodes.filter((n) => !n.parent || navOpen.has(n.parent.id)));

  function toggleNav(stepId: string) {
    const next = new Set(navOpen);
    if (next.has(stepId)) next.delete(stepId);
    else next.add(stepId);
    navOpen = next;
  }

  const doneCount = (node: NodeDef) => node.children.filter((c) => resolved(c.id)).length;

  async function go(nodeId: string | null | undefined, focus = true) {
    if (!nodeId) return;
    if (preview) {
      // The preview lives on the draft's page; keep its other parameters.
      const q = new URLSearchParams(router.search);
      q.set('n', nodeId);
      router.go(`${router.path}?${q}`, { replace: true });
    } else {
      router.go(`/r/${id}?n=${encodeURIComponent(nodeId)}`, { replace: true });
    }
    stepsOpen = false;
    skipping = false;
    const n = nodes.find((x) => x.node.id === nodeId);
    if (n) announce = `Now on ${n.number} ${n.node.title || 'Untitled'}`;
    if (focus) {
      await tick();
      document.getElementById('node-title')?.focus();
    }
  }

  // ---- What blocks completing a node (RUN-11), mirrored from the server's rules -------------

  function blockers(node: NodeDef): string[] {
    const out: string[] = [];
    for (const v of node.verifications) {
      if (v.optional) continue;
      const s = run?.state.verifications[v.id];
      // A value typed but not sent yet counts: Complete sends it first.
      const typed = conn.drafts[v.id];
      const ok =
        v.kind.type === 'checkbox'
          ? !!s?.checked
          : v.kind.type === 'number'
            ? typed !== undefined || s?.number != null
            : v.kind.type === 'text'
              ? !!(typed ?? s?.text ?? '').trim()
              : v.kind.type === 'part'
                ? (s?.parts?.length ?? 0) > 0
                : (s?.images.length ?? 0) > 0;
      if (!ok) out.push(checkName(v));
    }
    const open = node.children.filter((c) => !resolved(c.id)).length;
    if (open) out.push(`${open} substep${open === 1 ? '' : 's'}`);
    return out;
  }

  const currentBlockers = $derived(current ? blockers(current.node) : []);
  const issuesFor = (nodeId: string) => (run?.issues ?? []).filter((i) => 'node_id' in i && i.node_id === nodeId);

  // One action at a time, so a double tap can't complete and then undo.
  let busy = $state(false);

  async function act(task: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await task();
    } finally {
      busy = false;
    }
  }

  /** After the last step, say what's next instead of silently staying put. */
  function advanceFrom(at: string) {
    const next = nextUnresolved(at);
    if (next && next !== at) go(next);
    else if (run && run.remaining.length === 0 && !run.state.inactive) toast('All steps are done. Complete the run when you’re ready.');
  }

  function complete() {
    return act(async () => {
      if (!current) return;
      const n = current;
      await conn.flushInputs();
      const res = await conn.submit({ type: 'node.completed', payload: { node_id: n.node.id } });
      if (res[0]?.status === 'accepted') {
        // Undo straight from the toast, without walking back to the step.
        toast(`Completed ${n.number}`, 'info', { label: 'Undo', run: () => conn.submit({ type: 'node.undone', payload: { node_id: n.node.id } }) });
        advanceFrom(n.node.id);
      }
    });
  }

  function undo() {
    return act(async () => {
      if (current) await conn.submit({ type: 'node.undone', payload: { node_id: current.node.id } });
    });
  }

  // ---- Skip (RUN-13): click Skip, give a reason, click Skip again ---------------------------

  let skipping = $state(false);
  let reason = $state('');

  function confirmSkip(e: SubmitEvent) {
    e.preventDefault();
    return act(async () => {
      if (!current || !reason.trim()) return;
      const n = current;
      // Skipping a step also skips its unresolved substeps, each as its own event.
      const targets = [...n.node.children.filter((c) => !resolved(c.id)).map((c) => c.id), n.node.id];
      const res = await conn.submit(...targets.map((node_id) => ({ type: 'node.skipped' as const, payload: { node_id, reason: reason.trim() } })));
      if (res.every((r) => r.status === 'accepted')) {
        skipping = false;
        reason = '';
        toast(`Skipped ${n.number}`, 'info', {
          label: 'Undo',
          run: () => conn.submit(...targets.map((node_id) => ({ type: 'node.undone' as const, payload: { node_id } }))),
        });
        advanceFrom(n.node.id);
      }
    });
  }

  // ---- Completing the run (RUN-06/07) -------------------------------------------------------

  let remainingOpen = $state(false);

  let completeMakeOpen = $state(false);
  let cancelOpen = $state(false);

  async function completeRun() {
    if (!run) return;
    if (run.state.inactive) return toast('This run is canceled. Un-cancel it from the menu to complete it.', 'info');
    if (run.remaining.length) {
      remainingOpen = true;
      return;
    }
    if (stockRun) {
      // MAKE-07: online only, from the completion screen.
      if (conn.status !== 'online') {
        toast('This run updates stock, so it can only be completed online.', 'info');
        return;
      }
      completeMakeOpen = true;
      return;
    }
    const ok = await confirmAction({
      title: 'Complete this run?',
      warning: 'This can’t be reopened',
      message: `All ${run.progress.total} steps are resolved${run.issues.length ? ` with ${run.issues.length} issue${run.issues.length === 1 ? '' : 's'}` : ''}. After completing, the run is read-only except for comments.`,
      confirmLabel: 'Complete run',
      danger: true,
    });
    if (ok && (await conn.submit({ type: 'run.completed', payload: {} }))[0]?.status === 'accepted') feedback.settle('Run completed');
  }

  const describeRemaining = (r: Remaining) => {
    const n = nodes.find((x) => x.node.id === r.node_id);
    const label = `${n?.number ?? ''} ${n?.node.title ?? ''}`.trim();
    if (r.kind === 'unresolved') return `${label}: not done yet`;
    if (r.kind === 'unresolved_substep') return `${label}: has open substeps`;
    const v = n?.node.verifications.find((x) => x.id === r.verification_id);
    return `${label}: “${v?.label ?? 'verification'}” is missing`;
  };

  const describeIssue = (i: Issue) => {
    // MAKE-10: scrap recorded at completion.
    if (i.kind === 'scrapped') return `Scrapped ${i.qty} × ${i.name}: “${i.reason}”`;
    const n = nodes.find((x) => x.node.id === i.node_id);
    const label = `${n?.number ?? ''} ${n?.node.title ?? ''}`.trim();
    if (i.kind === 'skipped') {
      const s = run?.state.nodes[i.node_id];
      return `${label}: skipped${s?.status === 'skipped' ? ` (“${s.reason}”)` : ''}`;
    }
    if (i.kind === 'discrepancy') return `${label}: changed after the run was completed`;
    const v = n?.node.verifications.find((x) => x.id === i.verification_id);
    return `${label}: ${v?.label ?? 'value'} ${i.value} is out of range`;
  };

  // ---- Dialogs and menu ----------------------------------------------------------------------

  let stepsOpen = $state(false);
  let exportOpen = $state(false);

  // EXP-02: the full history goes in the export, so fetch it fresh.
  async function doExport(format: ExportFormat) {
    const history = await runsApi.history(id);
    const people = { ...conn.people, ...((history as { people?: Record<string, string> }).people ?? {}) };
    await exportRun(conn.detail!, history, people, format);
  }
  let issuesOpen = $state(false);
  let historyOpen = $state(false);
  let historyNode = $state('');
  let renameOpen = $state(false);
  let deadlineOpen = $state(false);
  let deadlineValue = $state('');
  let assignOpen = $state(false);
  let shortcutsOpen = $state(false);
  // RUN-24: the category it's filed under, as last saved here (else as loaded).
  let fileOpen = $state(false);
  let filedAs = $state<string | null | undefined>(undefined);
  let viewing = $state<{ src: string; alt: string } | null>(null);

  /** A time as a datetime-local value in this device's timezone. */
  function localInput(ms: number): string {
    return new Date(ms - new Date(ms).getTimezoneOffset() * 60_000).toISOString().slice(0, 16);
  }

  function openDeadline() {
    deadlineValue = run?.state.deadline ? localInput(run.state.deadline.utc_ms) : '';
    deadlineOpen = true;
  }

  async function setDeadline(value: string) {
    const deadline = value ? { utc_ms: new Date(value).getTime(), tz: deviceTimezone() } : null;
    if ((await conn.submit({ type: 'run.deadline_set', payload: { deadline } }))[0]?.status === 'accepted') deadlineOpen = false;
  }


  async function toggleInactive() {
    if (!run) return;
    const next = !run.state.inactive;
    // MAKE-13: an unfinished run that uses stock is canceled online, giving its stock back.
    if (next && stockRun && !completed) {
      if (conn.status !== 'online') return toast('Canceling a run that uses stock needs a connection: its stock goes back.', 'info');
      cancelOpen = true;
      return;
    }
    const ok = await confirmAction(
      completed
        ? {
            title: next ? 'Mark this run inactive?' : 'Reactivate this run?',
            message: next ? 'It will be hidden from run lists. Nothing is deleted and its history stays.' : 'It will show in run lists again.',
            confirmLabel: next ? 'Mark inactive' : 'Reactivate',
            danger: next,
          }
        : {
            title: next ? 'Cancel this run?' : 'Un-cancel this run?',
            message: next
              ? 'It’s hidden from run lists and can’t be completed. Nothing is deleted; its history stays, and it can be un-canceled.'
              : stockRun
                ? 'It shows in run lists and can be completed again. Its stock went back when it was canceled, so get it again before starting.'
                : 'It shows in run lists and can be completed again.',
            confirmLabel: next ? 'Cancel run' : 'Un-cancel',
            danger: next,
          },
    );
    if (ok && (await conn.submit({ type: 'run.inactive_set', payload: { inactive: next } }))[0]?.status === 'accepted') planBump++;
  }

  const menu = $derived.by((): MenuItem[] => [
    { label: 'Start the preview over', hidden: !preview, onselect: () => preview?.onrestart() },
    { label: 'Steps', onselect: () => (stepsOpen = true) },
    {
      label: 'History',
      hidden: !!preview,
      onselect: () => {
        historyNode = '';
        historyOpen = true;
      },
    },
    { label: `Issues (${run?.issues.length ?? 0})`, onselect: () => (issuesOpen = true) },
    { label: runExtraName(summary ?? { procedure_title: '', letter: '', number: null }, run?.state.name) ? 'Rename run' : 'Name this run', hidden: !canAct || !!preview, onselect: () => (renameOpen = true) },
    { label: run?.state.deadline ? 'Change deadline' : 'Set deadline', hidden: !canAct || !!preview, onselect: openDeadline },
    { label: 'Category…', hidden: !conn.canEdit || !proc?.workspace?.role || !!preview, onselect: () => (fileOpen = true) },
    // Assignees are the procedure's workspace members (WS-04); a personal workspace has only you.
    { label: 'Assign people', hidden: !canAct || !proc?.workspace?.role || !!proc?.workspace?.personal || !!preview, onselect: () => (assignOpen = true) },
    { label: 'Complete run…', hidden: !canAct || (run?.remaining.length ?? 0) === 0, onselect: () => (remainingOpen = true) },
    { label: 'Export…', hidden: !conn.detail || !!preview, onselect: () => (exportOpen = true) },
    ...(preview ? [] : [keepOffline.item('runs', run ? id : undefined)]),
    { label: 'Keyboard shortcuts', onselect: () => (shortcutsOpen = true) },
    {
      label: completed ? (run?.state.inactive ? 'Reactivate run' : 'Mark run inactive') : run?.state.inactive ? 'Un-cancel run' : 'Cancel run',
      hidden: !conn.canEdit || !!preview,
      danger: !run?.state.inactive,
      onselect: toggleInactive,
    },
  ]);

  // Desktop shortcuts (UI-05), ignored while typing in a field or with a dialog open.
  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    if (t.closest('input, textarea, select, [contenteditable], dialog') || e.altKey) return;
    if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
      if (canAct && current && !resolved(current.node.id) && currentBlockers.length === 0) {
        e.preventDefault();
        complete();
      }
      return;
    }
    if (e.ctrlKey || e.metaKey) return;
    if (e.key === 'j' || e.key === 'ArrowDown') {
      if (index < nodes.length - 1) {
        e.preventDefault();
        go(nodes[index + 1]?.node.id);
      }
    } else if (e.key === 'k' || e.key === 'ArrowUp') {
      if (index > 0) {
        e.preventDefault();
        go(nodes[index - 1]?.node.id);
      }
    } else if (e.key === 'n') {
      go(nextUnresolved(currentId));
    } else if (e.key === 's' && canAct && current && !resolved(current.node.id)) {
      e.preventDefault();
      skipping = true;
    } else if (e.key === 'u' && canAct && current && resolved(current.node.id)) {
      undo();
    } else if (e.key === '?') {
      shortcutsOpen = true;
    }
  }

  const statusText = (s: string) => (s === 'completed' ? 'completed' : s === 'skipped' ? 'skipped' : 'to do');
  const icon = (s: string) => (s === 'completed' ? '✓' : s === 'skipped' ? '⤼' : '○');
  const deadlineText = $derived.by(() => {
    const d = run?.state.deadline;
    if (!d) return '';
    const local = formatTime(d.utc_ms);
    const theirs = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short', timeZone: d.tz }).format(new Date(d.utc_ms));
    return d.tz === deviceTimezone() ? local : `${local} (${theirs} ${d.tz})`;
  });
</script>

<svelte:window onkeydown={onKey} />

{#if conn.error && !run}
  <section class="card narrow stack">
    <h1>Run unavailable</h1>
    <p>
      {conn.error === 'no_access'
        ? 'This run doesn’t exist, or its procedure hasn’t been shared with you. Ask whoever sent you the link to share the procedure with you.'
        : conn.error}
    </p>
    <div class="row">
      {#if conn.error !== 'no_access'}<button class="button primary" onclick={() => conn.load()}>Try again</button>{/if}
      <a class="button" href="/" onclick={navigate}>Go to Home</a>
    </div>
  </section>
{:else if run && summary}
  <section class="stack run-page">
    {#if preview}
      <PageHeader title={summary.procedure_title}>
        {#snippet crumbs()}
          <Breadcrumb category={proc?.category_id ?? null} workspace={proc?.workspace ?? null} trail={[{ href: `/p/${summary.procedure_id}`, label: summary.procedure_title }]} />
        {/snippet}
        {#snippet status()}
          <span class="tag tag-draft hide-phone">Preview of Rev {summary!.letter}</span>
          {#if completed}<span class="tag tag-ok">Completed</span>{/if}
        {/snippet}
        {#snippet meta()}
          Preview of Rev {summary!.letter}: how a run of it will look and behave. Nothing you do here is saved.
        {/snippet}
        {#snippet actions()}
          <button class="button primary" onclick={preview!.onexit}>{preview!.draft ? 'Back to editing' : `Back to Rev ${summary!.letter}`}</button>
          <Menu items={menu} />
        {/snippet}
      </PageHeader>
    {:else}
    <PageHeader title={runSerial(summary)}>
      {#snippet crumbs()}
        <Breadcrumb category={proc?.category_id ?? null} workspace={proc?.workspace ?? null} trail={[{ href: `/p/${summary.procedure_id}`, label: summary.procedure_title }, { href: `/p/${summary.procedure_id}/rev/${summary.letter}`, label: `Rev ${summary.letter}` }]} />
      {/snippet}
      {#snippet status()}
        {#if completed}<span class="tag tag-ok">Completed</span>{:else if !run!.state.inactive}<span class="tag tag-draft">Open</span>{/if}
        {#if run!.state.inactive}<span class="tag">{completed ? 'Inactive' : 'Canceled'}</span>{/if}
      {/snippet}
      {#snippet meta()}
        {#if runNumber(summary!)}<span class="mono" data-testid="run-number">{runNumber(summary!)}</span>&nbsp;·&nbsp;{/if}{#if runExtraName(summary!, run!.state.name)}<strong>{runExtraName(summary!, run!.state.name)}</strong>&nbsp;·&nbsp;{/if}Started {formatTime(summary!.created_ms)} by {summary!.creator_name}
        {#if deadlineText}&nbsp;· Due {deadlineText}{/if}
        {#if run!.state.assignees.length}&nbsp;· Assigned to {run!.state.assignees.map((a) => conn.name(a)).join(', ')}{/if}
      {/snippet}
      {#snippet actions()}
        <!-- On phones the bottom bar has it; the header stays one line. -->
        {#if canAct && !run!.state.inactive && run!.remaining.length === 0}<button class="button primary hide-phone" onclick={completeRun}>Complete run</button>{/if}
        <Menu items={menu} />
      {/snippet}
    </PageHeader>
    {/if}

    <div class="run-bar" role="region" aria-label="Run progress">
      <ProgressBar completed={run.progress.completed} skipped={run.progress.skipped} total={run.progress.total} />
      <button class="button issues-btn" class:has-issues={run.issues.length > 0} onclick={() => (issuesOpen = true)}>
        {run.issues.length} issue{run.issues.length === 1 ? '' : 's'}
      </button>
      <span class="sync small">
        <span class="dot" class:offline={conn.status !== 'online'} aria-hidden="true"></span>
        <span class="sync-text">{preview ? 'Preview' : conn.pending ? 'Saving…' : conn.status === 'online' ? 'Live' : conn.status === 'connecting' ? 'Connecting…' : 'Offline'}</span>
      </span>
    </div>

    {#if !completed && !preview && awaitingNumbers}
      <p class="banner" role="status">Serial numbers for what this run makes are given when it syncs.</p>
    {/if}
    {#if !completed && reserved.length}
      <div class="banner row wrap reserved" role="status" aria-label="What this run makes">
        <div class="grow stack-tight">
          {#each reserved as o (o.part_id)}
            <p>
              Makes <strong>{o.name}</strong> <span class="mono">{o.ipn}</span>
              {#if o.serials.length || o.lot}
                · {o.serials.length ? `Serial${o.serials.length === 1 ? '' : 's'}` : 'Lot'}
                <strong class="mono">{o.serials.length ? o.serials.join(', ') : o.lot}</strong>
              {/if}
            </p>
          {/each}
        </div>
        {#if proc?.workspace && !preview}
          <button class="button small" onclick={labelReserved} disabled={conn.status !== 'online'} title={conn.status === 'online' ? undefined : 'Labels need a connection'}>
            Print label{reserved.reduce((n, o) => n + Math.max(1, o.serials.length), 0) === 1 ? '' : 's'}
          </button>
        {/if}
      </div>
    {/if}
    {#if !completed && !preview && !run.state.inactive && plan && proc?.workspace}
      <RunStock runId={id} workspaceId={proc.workspace.id} {plan} canAct={canAct} online={conn.status === 'online'} onchange={() => planBump++} />
    {/if}
    {#if shortages.length}
      <p class="banner banner-warn" role="status">
        Not enough in stock for this run: {shortages.map((i) => `${i.name} (short ${i.short}${i.unit ? ` ${i.unit}` : ''})`).join(', ')}. You can still work through it.
      </p>
    {/if}
    {#if completed && run.state.completion?.make?.made.length}
      <div class="banner row wrap" role="status">
        <span class="grow">
          Made
          {#if madeViews.length && proc?.workspace}
            {#each madeViews as v, i (v.item.id)}{i ? ', ' : ' '}<a href={`/w/${proc.workspace.id}/stock/${v.item.id}`} onclick={navigate}>{itemName(v)}</a>{/each}.
          {:else}
            {run.state.completion.make.made.length} stock item{run.state.completion.make.made.length === 1 ? '' : 's'}.
          {/if}
        </span>
        {#if proc?.workspace}<button class="button small primary" onclick={() => labelMade('made')}>Print label{run.state.completion.make.made.length === 1 ? '' : 's'}</button>{/if}
      </div>
    {/if}
    {#if completed && offcutViews.length && proc?.workspace}
      <div class="banner row wrap" role="status" data-testid="run-offcuts">
        <span class="grow">
          Cut from raw material, {offcutViews.length === 1 ? 'one piece is' : `${offcutViews.length} pieces are`} left:
          {#each offcutViews as v, i (v.item.id)}{i ? ', ' : ' '}<a href={`/w/${proc.workspace.id}/stock/${v.item.id}`} onclick={navigate}>{itemName(v)}{v.item.size ? ` (${sizeShort(v.item.size)})` : ''}</a>{/each}. Label {offcutViews.length === 1 ? 'it' : 'them'} with the new size.
        </span>
        <button class="button small primary" onclick={() => labelMade('offcuts')}>Print label{offcutViews.length === 1 ? '' : 's'}</button>
      </div>
    {/if}
    {#if proc?.workspace && (madeViews.length || offcutViews.length || (!completed && reserved.length))}
      <LabelDialog bind:open={labelsOpen} workspaceId={proc.workspace.id} records={madeLabels} title={labelsTitle} />
    {/if}
    {#if completed}
      <p class="banner" role="status">
        Completed by {conn.name(run.state.completion?.by)}. The run is read-only; comments can still be added.
        {#if run.state.post_completion.length}{run.state.post_completion.length} change{run.state.post_completion.length === 1 ? ' was' : 's were'} made after completion and kept in history without being applied.{/if}
      </p>
    {/if}

    <div class="run-layout">
      <!-- Stops above the action bar docked at the bottom, so it scrolls on its own. -->
      <nav class="step-nav card" aria-label="Steps" use:fitToViewport={() => (document.querySelector('.action-bar')?.getBoundingClientRect().height ?? 0) + 16}>
        <ol>
          {#each navVisible as n (n.node.id)}
            {@const kids = n.node.children.length}
            <li class="run-nav-row" class:substep={n.parent !== null}>
              {#if !n.parent}
                {#if kids}
                  <button
                    class="row-caret"
                    aria-expanded={navOpen.has(n.node.id)}
                    aria-label={`${navOpen.has(n.node.id) ? 'Hide' : 'Show'} the ${kids} substep${kids === 1 ? '' : 's'} of ${n.number}`}
                    onclick={() => toggleNav(n.node.id)}
                    ><svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"
                      ><path d="M6 3.5 10.5 8 6 12.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg
                    ></button
                  >
                {:else}
                  <span class="row-caret" aria-hidden="true"></span>
                {/if}
              {/if}
              <button
                class="step-link"
                class:current={n.node.id === currentId}
                class:holds-current={!n.parent && current?.parent?.id === n.node.id && !navOpen.has(n.node.id)}
                onclick={() => go(n.node.id)}
                aria-current={n.node.id === currentId ? 'step' : undefined}
                aria-label={`${n.number} ${n.node.title || 'Untitled'}: ${statusText(statusOf(n.node.id))}${issuesFor(n.node.id).length ? ', has issues' : ''}`}
              >
                <span class={`st st-${statusOf(n.node.id)}`} aria-hidden="true">{icon(statusOf(n.node.id))}</span>
                <span class="num">{n.number}</span>
                <span class="grow">{n.node.title || 'Untitled'}</span>
                {#if kids && !navOpen.has(n.node.id)}<span class="small muted" aria-hidden="true">{doneCount(n.node)}/{kids}</span>{/if}
                {#if issuesFor(n.node.id).length}<span class="issue-dot" aria-label="Has issues">!</span>{/if}
              </button>
            </li>
          {/each}
        </ol>
      </nav>

      {#if current}
        {@const st = run.state.nodes[current.node.id]}
        <div class="node-column stack">
        <article class="node-panel card stack" aria-labelledby="node-title">
          {#if current.parent}<p class="muted small">Step {current.number.split('.')[0]} · {current.parent.title}</p>{/if}
          <div class="row node-head-row">
            <h2 id="node-title" class="grow" tabindex="-1"><span class="num">{current.number}</span> {current.node.title || 'Untitled'}</h2>
            {#if st?.status === 'completed'}<span class="tag tag-ok">Completed</span>{:else if st?.status === 'skipped'}<span class="tag tag-warn">Skipped</span>{:else}<span class="tag tag-muted">To do</span>{/if}
            {#if !preview}
              <button
                class="button icon history-btn"
                title="History of this step"
                aria-label={`History of ${current.number}`}
                onclick={() => {
                  historyNode = current!.node.id;
                  historyOpen = true;
                }}
                ><svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"
                  ><path d="M3.5 12a8.5 8.5 0 1 0 2.5-6" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" /><path d="M3 4v4h4" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" /><path d="M12 7.5V12l3 2" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" /></svg
                ></button
              >
            {/if}
          </div>
          {#if st && st.status !== 'unresolved'}
            <p class="muted small">
              {st.status === 'completed' ? 'Completed' : 'Skipped'} by {conn.name(st.by)} · {formatTime(st.hlc.ms)}
              {#if st.status === 'skipped'}<br />Reason: “{st.reason}”{/if}
            </p>
          {/if}
          {#each issuesFor(current.node.id) as issue, i (i)}<p class="issue-line small">⚠ {describeIssue(issue)}</p>{/each}

          {#if current.node.instructions.trim()}<Markdown source={current.node.instructions} onimage={(src, alt) => (viewing = { src, alt })} />{/if}

          {#if current.node.verifications.length}
            <div class="stack">
              {#each current.node.verifications as v (v.id)}
                <VerificationInput {conn} nodeId={current.node.id} def={v} vs={run.state.verifications[v.id]} disabled={!canAct || resolved(current.node.id)} procedureId={summary.procedure_id} {plan} />
              {/each}
            </div>
            {#if canAct && resolved(current.node.id)}<p class="muted small">Undo this step to change its values.</p>{/if}
          {/if}

          {#if current.node.children.length}
            <div class="stack-tight">
              <span class="small muted">Substeps</span>
              {#each current.node.children as c, ci (c.id)}
                <button class="step-link substep" onclick={() => go(c.id)} aria-label={`${current.number}.${ci + 1} ${c.title || 'Untitled'}: ${statusText(statusOf(c.id))}`}>
                  <span class={`st st-${statusOf(c.id)}`} aria-hidden="true">{icon(statusOf(c.id))}</span>
                  <span class="num">{current.number}.{ci + 1}</span><span class="grow">{c.title || 'Untitled'}</span>
                </button>
              {/each}
            </div>
          {/if}

        </article>
        <!-- Comments are extra, never needed to finish a step: their own card, below the step. -->
        <section class="card comments-card">
          <CommentThread {conn} nodeId={current.node.id} procedureId={summary.procedure_id} />
        </section>
        </div>
      {:else}
        <p class="card empty muted">This revision has no steps.</p>
      {/if}
    </div>

    <!-- UI-02/03: the step's main actions stay reachable at the bottom on every screen size. -->
    <div class="action-bar" role="toolbar" aria-label="Step actions">
      {#if current && canAct && !resolved(current.node.id) && currentBlockers.length}
        <p class="small muted blockers" id="blockers-note">To complete: {currentBlockers.join(', ')}</p>
      {/if}
      <div class="action-row">
        <button class="button" disabled={index <= 0} onclick={() => go(nodes[index - 1]?.node.id)} aria-label="Previous step">‹ <span class="hide-narrow">Previous</span></button>
        <button class="button show-narrow" onclick={() => (stepsOpen = true)}>Steps</button>
        <!-- The step's own actions take the middle, however many there are, so Previous, Steps
             and Next never move when a step is completed (here or by someone else). -->
        <div class="action-main">
        {#if canAct && run.remaining.length === 0}
          <!-- Everything is resolved: finishing the run is the next thing to do. -->
          {#if current && resolved(current.node.id)}<button class="button" disabled={busy} onclick={undo}>Undo</button>{/if}
          {#if !run.state.inactive}<button class="button primary" disabled={busy} onclick={completeRun}>Complete run</button>{/if}
        {:else if current && canAct}
          {#if resolved(current.node.id)}
            <button class="button" disabled={busy} onclick={undo}>Undo</button>
          {:else}
            <button class="button skip-btn" disabled={busy} onclick={() => (skipping = true)}>Skip</button>
            <button class="button primary" disabled={busy || currentBlockers.length > 0} onclick={complete} aria-describedby={currentBlockers.length ? 'blockers-note' : undefined}>Complete</button>
          {/if}
        {/if}
        </div>
        <button class="button" disabled={index >= nodes.length - 1} onclick={() => go(nodes[index + 1]?.node.id)} aria-label="Next step"><span class="hide-narrow">Next</span> ›</button>
      </div>
    </div>
    <p class="sr-only" aria-live="polite">{announce}</p>
  </section>

  <Dialog bind:open={skipping} title={current ? `Skip ${current.number}?` : 'Skip'}>
    {#if current}
      <form class="stack" onsubmit={confirmSkip}>
        <label>
          Why are you skipping it? <span class="muted small">(required, recorded in the run)</span>
          <textarea bind:value={reason} rows="3" maxlength="2000" required></textarea>
        </label>
        {#if current.node.children.some((c) => !resolved(c.id))}
          <p class="small muted">Its open substeps will be skipped too, with the same reason.</p>
        {/if}
        <div class="row dialog-actions">
          <button type="button" class="button" onclick={() => (skipping = false)}>Cancel</button>
          <button class="button danger-solid" disabled={busy || !reason.trim()}>Skip {current.number}</button>
        </div>
      </form>
    {/if}
  </Dialog>

  {#if proc?.workspace && summary}
    <FileDialog
      bind:open={fileOpen}
      workspaceId={proc.workspace.id}
      what="run"
      current={filedAs !== undefined ? filedAs : summary.category_id}
      onsave={async (c) => {
        filedAs = (await runsApi.file(id, c)).category_id;
        toast(filedAs ? 'Filed.' : 'Not filed now.');
      }}
    />
  {/if}
  <Dialog bind:open={shortcutsOpen} title="Keyboard shortcuts">
    <dl class="shortcuts">
      <dt><kbd>Ctrl</kbd> + <kbd>Enter</kbd></dt><dd>Complete this step</dd>
      <dt><kbd>J</kbd> or <kbd>↓</kbd></dt><dd>Next step</dd>
      <dt><kbd>K</kbd> or <kbd>↑</kbd></dt><dd>Previous step</dd>
      <dt><kbd>N</kbd></dt><dd>Next step that isn’t done</dd>
      <dt><kbd>S</kbd></dt><dd>Skip this step</dd>
      <dt><kbd>U</kbd></dt><dd>Undo this step</dd>
      <dt><kbd>?</kbd></dt><dd>Show these shortcuts</dd>
    </dl>
    <p class="muted small">Shortcuts don’t apply while you’re typing in a field.</p>
  </Dialog>

  <Dialog bind:open={stepsOpen} title="Steps">
    <ol class="step-nav-list">
      {#each nodes as n (n.node.id)}
        <li>
          <button
            class="step-link"
            class:current={n.node.id === currentId}
            class:substep={n.parent !== null}
            onclick={() => go(n.node.id)}
            aria-label={`${n.number} ${n.node.title || 'Untitled'}: ${statusText(statusOf(n.node.id))}`}
          >
            <span class={`st st-${statusOf(n.node.id)}`} aria-hidden="true">{icon(statusOf(n.node.id))}</span>
            <span class="num">{n.number}</span><span class="grow">{n.node.title || 'Untitled'}</span>
            {#if issuesFor(n.node.id).length}<span class="issue-dot">!</span>{/if}
          </button>
        </li>
      {/each}
    </ol>
  </Dialog>

  <CompleteMakeDialog bind:open={completeMakeOpen} {conn} issues={run.issues.length} workspaceId={proc?.workspace?.id ?? null} />
  <CancelRunDialog bind:open={cancelOpen} runId={id} {plan} ondone={() => (conn.load(), planBump++)} />

  <Dialog bind:open={issuesOpen} title={`Issues (${run.issues.length})`}>
    <ul class="list">
      {#each run.issues as issue, i (i)}
        <li><button class="button wide" onclick={() => ((issuesOpen = false), 'node_id' in issue && go(issue.node_id))}>⚠ {describeIssue(issue)}</button></li>
      {:else}
        <li class="muted">No issues.</li>
      {/each}
    </ul>
  </Dialog>

  <Dialog bind:open={remainingOpen} title="Not ready to complete">
    <p>These still need to be done before the run can be completed:</p>
    <ul class="list">
      {#each run.remaining as r, i (i)}
        <li><button class="button wide" onclick={() => ((remainingOpen = false), go(r.kind === 'unresolved_substep' ? r.substep_id : r.node_id))}>{describeRemaining(r)}</button></li>
      {/each}
    </ul>
  </Dialog>

  <ExportDialog bind:open={exportOpen} title="Export run" run={doExport} />
  <HistoryDialog bind:open={historyOpen} runId={id} {run} bind:nodeFilter={historyNode} />

  <NameDialog
    bind:open={renameOpen}
    title="Run name"
    label="Name (optional, e.g. Night test)"
    allowEmpty
    initial={runExtraName(summary, run.state.name)}
    onsubmit={async (name) => {
      const r = await conn.submit({ type: 'run.renamed', payload: { name } });
      if (r[0]?.status !== 'accepted') throw new Error(r[0]?.reason ?? 'Not saved');
    }}
  />

  <Dialog bind:open={deadlineOpen} title="Deadline">
    <form
      class="stack"
      onsubmit={(e) => {
        e.preventDefault();
        setDeadline(deadlineValue);
      }}
    >
      <label>
        Due
        <input type="datetime-local" bind:value={deadlineValue} />
        <span class="muted small">In your timezone, {deviceTimezone()}. No reminders are sent.</span>
      </label>
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (deadlineOpen = false)}>Cancel</button>
        {#if run.state.deadline}<button type="button" class="button" onclick={() => setDeadline('')}>Remove deadline</button>{/if}
        <button class="button primary">Save</button>
      </div>
    </form>
  </Dialog>

  <Dialog bind:open={assignOpen} title="Assign people">
    <p class="muted small">Assignment is a reminder of who should do this run. Anyone with edit access can work on it.</p>
    {#if !proc?.workspace?.role}
      <p class="muted small">Runs can be assigned to members of this procedure's workspace, and you're not one of them.</p>
    {:else}
    <PeoplePicker
      workspaceId={proc.workspace.id}
      chosen={run.state.assignees.map((a) => ({ id: a, display_name: conn.name(a) }))}
      onadd={(u) => {
        conn.people = { ...conn.people, [u.id]: u.display_name };
        conn.submit({ type: 'run.assigned', payload: { user_id: u.id } });
      }}
      onremove={(uid) => conn.submit({ type: 'run.unassigned', payload: { user_id: uid } })}
    />
    {/if}
  </Dialog>

  <ImageViewer bind:image={viewing} />
{:else}
  <p class="muted">Loading run…</p>
{/if}
