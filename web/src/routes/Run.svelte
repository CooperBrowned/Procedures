<script lang="ts">
  import { onDestroy } from 'svelte';
  import Breadcrumb from '../lib/components/Breadcrumb.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import ExportDialog from '../lib/components/ExportDialog.svelte';
  import ImageViewer from '../lib/components/ImageViewer.svelte';
  import Markdown from '../lib/components/Markdown.svelte';
  import Menu, { type MenuItem } from '../lib/components/Menu.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import ProgressBar from '../lib/components/ProgressBar.svelte';
  import type { NodeDef } from '../lib/editor/content';
  import { exportRun, type ExportFormat } from '../lib/exchange';
  import { deviceTimezone } from '../lib/ids';
  import { flatNodes, runsApi, type Issue, type OrgUser, type Remaining } from '../lib/run/api';
  import CommentThread from '../lib/run/CommentThread.svelte';
  import { RunConnection } from '../lib/run/connection.svelte';
  import HistoryDialog from '../lib/run/HistoryDialog.svelte';
  import VerificationInput from '../lib/run/VerificationInput.svelte';
  import { router } from '../lib/router.svelte';
  import { keepOffline } from '../lib/offline/keep.svelte';
  import { session } from '../lib/session.svelte';
  import { formatTime } from '../lib/time';
  import { confirmAction, feedback, toast } from '../lib/ui/feedback.svelte';

  let { id }: { id: string } = $props();

  // svelte-ignore state_referenced_locally
  const conn = new RunConnection(id);
  onDestroy(() => conn.destroy());

  const run = $derived(conn.run);
  const summary = $derived(conn.detail?.summary);
  const nodes = $derived(run ? flatNodes(run.content) : []);
  const completed = $derived(!!run?.state.completion);
  const canAct = $derived(conn.canEdit && !completed);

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

  function go(nodeId: string | null | undefined) {
    if (!nodeId) return;
    router.go(`/r/${id}?n=${encodeURIComponent(nodeId)}`, { replace: true });
    stepsOpen = false;
    skipping = false;
  }

  // ---- What blocks completing a node (RUN-11), mirrored from the server's rules -------------

  function blockers(node: NodeDef): string[] {
    const out: string[] = [];
    for (const v of node.verifications) {
      if (v.optional) continue;
      const s = run?.state.verifications[v.id];
      const ok =
        v.kind.type === 'checkbox' ? !!s?.checked : v.kind.type === 'number' ? s?.number != null : v.kind.type === 'text' ? !!s?.text.trim() : (s?.images.length ?? 0) > 0;
      if (!ok) out.push(v.label || 'a required verification');
    }
    const open = node.children.filter((c) => !resolved(c.id)).length;
    if (open) out.push(`${open} substep${open === 1 ? '' : 's'}`);
    return out;
  }

  const currentBlockers = $derived(current ? blockers(current.node) : []);
  const issuesFor = (nodeId: string) => (run?.issues ?? []).filter((i) => i.node_id === nodeId);

  async function complete() {
    if (!current) return;
    const at = current.node.id;
    const res = await conn.submit({ type: 'node.completed', payload: { node_id: current.node.id } });
    if (res[0]?.status === 'accepted') {
      const next = nextUnresolved(at);
      if (next && next !== current.node.id) go(next);
    }
  }

  async function undo() {
    if (current) await conn.submit({ type: 'node.undone', payload: { node_id: current.node.id } });
  }

  // ---- Skip (RUN-13): click Skip, give a reason, click Skip again ---------------------------

  let skipping = $state(false);
  let reason = $state('');

  async function confirmSkip(e: SubmitEvent) {
    e.preventDefault();
    if (!current || !reason.trim()) return;
    const at = current.node.id;
    // Skipping a step also skips its unresolved substeps, each as its own event.
    const targets = [...current.node.children.filter((c) => !resolved(c.id)).map((c) => c.id), current.node.id];
    const res = await conn.submit(...targets.map((node_id) => ({ type: 'node.skipped' as const, payload: { node_id, reason: reason.trim() } })));
    if (res.every((r) => r.status === 'accepted')) {
      skipping = false;
      reason = '';
      go(nextUnresolved(at));
    }
  }

  // ---- Completing the run (RUN-06/07) -------------------------------------------------------

  let remainingOpen = $state(false);

  async function completeRun() {
    if (!run) return;
    if (run.remaining.length) {
      remainingOpen = true;
      return;
    }
    const ok = await confirmAction({
      title: 'Complete this run?',
      warning: 'This can’t be reopened',
      message: `All ${run.progress.total} steps are resolved${run.issues.length ? ` with ${run.issues.length} issue${run.issues.length === 1 ? '' : 's'}` : ''}. After completing, the run is read-only except for comments.`,
      confirmLabel: 'Complete run',
      danger: true,
    });
    if (ok && (await conn.submit({ type: 'run.completed', payload: {} }))[0]?.status === 'accepted') toast('Run completed');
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
  let orgUsers = $state<OrgUser[]>([]);
  let keepFull = $state(false);
  let viewing = $state<{ src: string; alt: string } | null>(null);

  async function setDeadline(value: string) {
    const deadline = value ? { utc_ms: new Date(value).getTime(), tz: deviceTimezone() } : null;
    if ((await conn.submit({ type: 'run.deadline_set', payload: { deadline } }))[0]?.status === 'accepted') deadlineOpen = false;
  }

  async function openAssign() {
    assignOpen = true;
    orgUsers = (await feedback.attempt(() => runsApi.orgUsers(''))) ?? [];
  }

  async function toggleInactive() {
    if (!run) return;
    const next = !run.state.inactive;
    const ok = await confirmAction({
      title: next ? 'Mark this run inactive?' : 'Reactivate this run?',
      message: next ? 'It will be hidden from run lists. Nothing is deleted and its history stays.' : 'It will show in run lists again.',
      confirmLabel: next ? 'Mark inactive' : 'Reactivate',
      danger: next,
    });
    if (ok) await conn.submit({ type: 'run.inactive_set', payload: { inactive: next } });
  }

  const menu = $derived.by((): MenuItem[] => [
    { label: 'Steps', onselect: () => (stepsOpen = true) },
    {
      label: 'History',
      onselect: () => {
        historyNode = '';
        historyOpen = true;
      },
    },
    { label: `Issues (${run?.issues.length ?? 0})`, onselect: () => (issuesOpen = true) },
    { label: 'Rename run', hidden: !canAct, onselect: () => (renameOpen = true) },
    { label: 'Set deadline', hidden: !canAct, onselect: () => (deadlineOpen = true) },
    { label: 'Assign people', hidden: !canAct || !session.me?.org_id, onselect: openAssign },
    { label: 'Complete run…', hidden: !canAct || (run?.remaining.length ?? 0) === 0, onselect: () => (remainingOpen = true) },
    { label: 'Export…', hidden: !conn.detail, onselect: () => (exportOpen = true) },
    keepOffline.item('runs', run ? id : undefined),
    { label: run?.state.inactive ? 'Reactivate run' : 'Mark run inactive', hidden: !conn.canEdit, danger: !run?.state.inactive, onselect: toggleInactive },
  ]);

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

{#if conn.error && !run}
  <section class="card narrow stack">
    <h1>Run unavailable</h1>
    <p>{conn.error === 'no_access' ? 'This run doesn’t exist, or its procedure hasn’t been shared with you.' : conn.error}</p>
  </section>
{:else if run && summary}
  <section class="stack run-page">
    <PageHeader title={run.state.name}>
      {#snippet crumbs()}
        <Breadcrumb crumbs={[]} ownedByMe={true} trail={[{ href: `/p/${summary.procedure_id}`, label: summary.procedure_title }, { href: `/p/${summary.procedure_id}/rev/${summary.letter}`, label: `Rev ${summary.letter}` }]} />
      {/snippet}
      {#snippet status()}
        {#if completed}<span class="tag tag-ok">Completed</span>{:else}<span class="tag tag-draft">Open</span>{/if}
        {#if run!.state.inactive}<span class="tag">Inactive</span>{/if}
      {/snippet}
      {#snippet meta()}
        Started {formatTime(summary!.created_ms)} by {summary!.creator_name}
        {#if deadlineText}&nbsp;· Due {deadlineText}{/if}
        {#if run!.state.assignees.length}&nbsp;· Assigned to {run!.state.assignees.map((a) => conn.name(a)).join(', ')}{/if}
      {/snippet}
      {#snippet actions()}
        {#if canAct && run!.remaining.length === 0}<button class="button primary" onclick={completeRun}>Complete run</button>{/if}
        <Menu items={menu} />
      {/snippet}
    </PageHeader>

    <div class="run-bar" role="region" aria-label="Run progress">
      <ProgressBar completed={run.progress.completed} skipped={run.progress.skipped} total={run.progress.total} />
      <button class="button issues-btn" class:has-issues={run.issues.length > 0} onclick={() => (issuesOpen = true)}>
        {run.issues.length} issue{run.issues.length === 1 ? '' : 's'}
      </button>
      <span class="sync small" role="status">
        <span class="dot" class:offline={conn.status !== 'online'} aria-hidden="true"></span>
        {conn.pending ? 'Saving…' : conn.status === 'online' ? 'Live' : conn.status === 'connecting' ? 'Connecting…' : 'Offline'}
      </span>
    </div>

    {#if completed}
      <p class="banner" role="status">
        Completed by {conn.name(run.state.completion?.by)}. The run is read-only; comments can still be added.
        {#if run.state.post_completion.length}{run.state.post_completion.length} change{run.state.post_completion.length === 1 ? ' was' : 's were'} made after completion and kept in history without being applied.{/if}
      </p>
    {/if}

    <div class="run-layout">
      <nav class="step-nav card" aria-label="Steps">
        <ol>
          {#each nodes as n (n.node.id)}
            <li>
              <button
                class="step-link"
                class:current={n.node.id === currentId}
                class:substep={n.parent !== null}
                onclick={() => go(n.node.id)}
                aria-current={n.node.id === currentId ? 'step' : undefined}
                aria-label={`${n.number} ${n.node.title || 'Untitled'}: ${statusText(statusOf(n.node.id))}${issuesFor(n.node.id).length ? ', has issues' : ''}`}
              >
                <span class={`st st-${statusOf(n.node.id)}`} aria-hidden="true">{icon(statusOf(n.node.id))}</span>
                <span class="num">{n.number}</span>
                <span class="grow">{n.node.title || 'Untitled'}</span>
                {#if issuesFor(n.node.id).length}<span class="issue-dot" aria-label="Has issues">!</span>{/if}
              </button>
            </li>
          {/each}
        </ol>
      </nav>

      {#if current}
        {@const st = run.state.nodes[current.node.id]}
        <article class="node-panel card stack" aria-labelledby="node-title">
          {#if current.parent}<p class="muted small">Step {current.number.split('.')[0]} · {current.parent.title}</p>{/if}
          <div class="row wrap">
            <h2 id="node-title" class="grow"><span class="num">{current.number}</span> {current.node.title || 'Untitled'}</h2>
            {#if st?.status === 'completed'}<span class="tag tag-ok">Completed</span>{:else if st?.status === 'skipped'}<span class="tag tag-warn">Skipped</span>{:else}<span class="tag tag-muted">To do</span>{/if}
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
                <VerificationInput {conn} nodeId={current.node.id} def={v} vs={run.state.verifications[v.id]} disabled={!canAct || resolved(current.node.id)} procedureId={summary.procedure_id} bind:keepFull />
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

          <CommentThread {conn} nodeId={current.node.id} procedureId={summary.procedure_id} />
          <button
            class="link small"
            onclick={() => {
              historyNode = current!.node.id;
              historyOpen = true;
            }}>History of this step</button
          >
        </article>
      {:else}
        <p class="card empty muted">This revision has no steps.</p>
      {/if}
    </div>

    <!-- UI-02/03: the step's main actions stay reachable at the bottom on every screen size. -->
    <div class="action-bar" role="toolbar" aria-label="Step actions">
      <button class="button" disabled={index <= 0} onclick={() => go(nodes[index - 1]?.node.id)} aria-label="Previous step">‹ <span class="hide-narrow">Previous</span></button>
      <button class="button show-narrow" onclick={() => (stepsOpen = true)}>Steps</button>
      <span class="grow"></span>
      {#if current && canAct}
        {#if resolved(current.node.id)}
          <button class="button" onclick={undo}>Undo</button>
        {:else}
          <button class="button" onclick={() => (skipping = !skipping)} aria-expanded={skipping}>Skip</button>
          <button class="button primary" disabled={currentBlockers.length > 0} onclick={complete} aria-describedby="blockers-note">Complete</button>
        {/if}
      {:else if canAct && run.remaining.length === 0}
        <button class="button primary" onclick={completeRun}>Complete run</button>
      {/if}
      <span class="grow"></span>
      <button class="button" disabled={index >= nodes.length - 1} onclick={() => go(nodes[index + 1]?.node.id)} aria-label="Next step"><span class="hide-narrow">Next</span> ›</button>
    </div>
    {#if current && canAct && !resolved(current.node.id) && currentBlockers.length}
      <p class="small muted blockers" id="blockers-note" aria-live="polite">To complete: {currentBlockers.join(', ')}</p>
    {/if}
    {#if skipping && current}
      <form class="card stack skip-form" onsubmit={confirmSkip}>
        <label>
          Why are you skipping {current.number}?
          <textarea bind:value={reason} rows="2" maxlength="2000" required placeholder="Reason (required)"></textarea>
        </label>
        {#if current.node.children.some((c) => !resolved(c.id))}
          <p class="small muted">Its open substeps will be skipped too, with the same reason.</p>
        {/if}
        <div class="row">
          <button type="button" class="button" onclick={() => (skipping = false)}>Cancel</button>
          <button class="button danger-solid" disabled={!reason.trim()}>Skip {current.number}</button>
        </div>
      </form>
    {/if}
  </section>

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

  <Dialog bind:open={issuesOpen} title={`Issues (${run.issues.length})`}>
    <ul class="list">
      {#each run.issues as issue, i (i)}
        <li><button class="button wide" onclick={() => ((issuesOpen = false), go(issue.node_id))}>⚠ {describeIssue(issue)}</button></li>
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
    title="Rename run"
    label="Name"
    initial={run.state.name}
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
        <button type="button" class="button" onclick={() => setDeadline('')}>Clear deadline</button>
        <button class="button primary">Save</button>
      </div>
    </form>
  </Dialog>

  <Dialog bind:open={assignOpen} title="Assign people">
    <p class="muted small">Assignment is a reminder of who should do this run. Anyone with edit access can work on it.</p>
    <ul class="list">
      {#each orgUsers as u (u.id)}
        {@const on = run.state.assignees.includes(u.id)}
        <li class="row">
          <span class="grow">{u.display_name} <span class="muted small">{u.email}</span></span>
          <button class="button" class:primary={!on} onclick={() => conn.submit({ type: on ? 'run.unassigned' : 'run.assigned', payload: { user_id: u.id } })}>{on ? 'Unassign' : 'Assign'}</button>
        </li>
      {:else}
        <li class="muted">Nobody else in your organization has signed in yet.</li>
      {/each}
    </ul>
  </Dialog>

  <ImageViewer bind:image={viewing} />
{:else}
  <p class="muted">Loading run…</p>
{/if}
