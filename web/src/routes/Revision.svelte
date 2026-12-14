<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import * as Y from 'yjs';
  import { isNoAccess, library, type ProcedureDetail } from '../lib/api';
  import Breadcrumb from '../lib/components/Breadcrumb.svelte';
  import ExportDialog from '../lib/components/ExportDialog.svelte';
  import Menu, { type MenuItem } from '../lib/components/Menu.svelte';
  import NoAccess from '../lib/components/NoAccess.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { procedureNumber } from '../lib/numbers';
  import RevisionView from '../lib/components/RevisionView.svelte';
  import RunList from '../lib/components/RunList.svelte';
  import StartRunDialog from '../lib/components/StartRunDialog.svelte';
  import { connection } from '../lib/connection.svelte';
  import { copyNodes } from '../lib/editor/clipboard';
  import { exportRevision } from '../lib/exchange';
  import { DraftConnection, draftSocketUrl, type DraftState } from '../lib/editor/connection';
  import type { RevisionContent } from '../lib/editor/content';
  import { toContent } from '../lib/editor/doc';
  import Editor from '../lib/editor/Editor.svelte';
  import { uuidv7 } from '../lib/ids';
  import { printChecklist } from '../lib/print';
  import { revisionApi, type RevisionDetail } from '../lib/editor/revisions';
  import { runsApi, type RunSummary } from '../lib/run/api';
  import { navigate, router } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';
  import { formatTime } from '../lib/time';
  import { confirmAction, feedback, toast } from '../lib/ui/feedback.svelte';
  import Run from './Run.svelte';
  import RevisionParts from '../lib/editor/RevisionParts.svelte';

  // SHR-04: /p/{id}/rev/{letter}.
  let { id, letter }: { id: string; letter: string } = $props();

  let proc = $state<ProcedureDetail | null>(null);
  let rev = $state<RevisionDetail | null>(null);
  let noAccess = $state(false);
  let notFound = $state(false);
  let conn = $state<DraftConnection | null>(null);
  let editor: Editor | undefined = $state();
  let startRun = $state(false);
  // The runs of this revision, listed above its steps.
  let runs = $state<RunSummary[] | null>(null);
  $effect(() => {
    const r = rev;
    runs = null;
    if (!r || r.state !== 'locked') return;
    runsApi
      .list(id, { revision: r.letter })
      .then((list) => (runs = list))
      .catch(() => (runs = []));
  });
  let exporting = $state(false);

  const canEdit = $derived(proc !== null && proc.role !== 'viewer');
  // EDIT-13: say plainly whether changes are saved.
  let draftState = $state<DraftState | null>(null);
  $effect(() => {
    const c = conn;
    draftState = null;
    return c?.subscribe((st) => (draftState = st));
  });
  const saveText = $derived.by(() => {
    if (!connection.online || draftState?.status === 'offline') return 'Offline, read-only';
    if (!draftState || draftState.status === 'connecting' || !draftState.synced) return 'Connecting…';
    return 'All changes saved';
  });
  /** The active draft, if there is one, for the "locked: edit the draft" hint. */
  const activeDraft = $derived(proc?.revisions.find((r) => r.state === 'draft' && !r.inactive));
  const isDraft = $derived(rev?.state === 'draft');
  const latest = $derived(proc?.revisions.at(-1));
  const hasActiveDraft = $derived(proc?.revisions.some((r) => r.state === 'draft' && !r.inactive) ?? false);

  // UI-09: opening a revision opens its procedure, for Home's Recent.
  $effect(() => {
    library.viewed(id);
  });

  async function load() {
    try {
      proc = await library.procedure(id);
      const summary = proc.revisions.find((r) => r.letter === letter);
      if (!summary) {
        notFound = true;
        return;
      }
      rev = await revisionApi.get(summary.id);
      conn?.destroy();
      conn = rev.state === 'draft' ? new DraftConnection(draftSocketUrl(rev.id), new Y.Doc()) : null;
      if (conn) {
        // When someone else locks it, switch to the locked view.
        conn.subscribe((s) => {
          if (s.status === 'locked' && rev?.state === 'draft') setTimeout(load, 300);
        });
      }
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else feedback.toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }

  $effect(() => {
    void id;
    void letter;
    load();
  });
  onDestroy(() => conn?.destroy());

  async function lock() {
    if (!rev) return;
    // REV-04: every time, with the warning in large type.
    const ok = await confirmAction({
      title: `Lock Rev ${rev.letter}?`,
      warning: 'THIS CANNOT BE UNDONE',
      message: `Rev ${rev.letter} will be frozen forever. Nobody will be able to edit it again, and runs can then be started from it. Changes after this need a new revision.`,
      acknowledge: `I understand Rev ${rev.letter} can never be edited again`,
      confirmLabel: `Lock Rev ${rev.letter}`,
      danger: true,
    });
    if (!ok) return;
    // A refusal says what to fix; it stays on screen (not a fading toast) until it's fixed.
    lockProblem = null;
    conn?.flush();
    try {
      const res = await revisionApi.lock(rev!.id);
      toast(`Rev ${res.letter} is locked`);
      await load();
    } catch (e) {
      lockProblem = e instanceof Error ? e.message : String(e);
    }
  }
  let lockProblem = $state<string | null>(null);
  let stepCount = $state(0);
  // "Step 2 “…”: choose…" → a button that opens step 2.
  const problemStep = $derived(lockProblem ? (/^Step (\d+(?:\.\d+)?)\b/.exec(lockProblem)?.[1] ?? null) : null);

  async function newRevision() {
    const res = await feedback.attempt(() => revisionApi.create(id));
    if (res) router.go(`/p/${id}/rev/${res.letter}`);
  }

  async function toggleInactive() {
    if (!rev) return;
    const next = !rev.inactive;
    const ok = await confirmAction({
      title: next ? `Mark Rev ${rev.letter} inactive?` : `Reactivate Rev ${rev.letter}?`,
      message: next
        ? 'It will be hidden by default and no new runs can start from it. Nothing is deleted, and existing runs stay available.'
        : 'It will show up again and runs can start from it.',
      confirmLabel: next ? 'Mark inactive' : 'Reactivate',
      danger: next,
    });
    if (!ok) return;
    if (await feedback.attempt(() => revisionApi.setInactive(rev!.id, next))) await load();
  }

  // ---- Preview: the revision exactly as a run of it will look (see Run's `preview`) ----------
  // It's in the address (?preview=1), so the browser's Back button returns to editing. The editor
  // stays mounted underneath, so its undo history survives a look at the preview.

  const previewing = $derived(router.param('preview') === '1');
  let preview = $state<{ content: RevisionContent; key: string } | null>(null);
  let pushedPreview = false;

  const previewContent = (): RevisionContent => (isDraft && conn ? toContent(conn.doc) : rev!.content);

  function openPreview() {
    if (!rev) return;
    preview = { content: previewContent(), key: uuidv7() };
    const q = new URLSearchParams(router.search);
    q.set('preview', '1');
    pushedPreview = true;
    router.go(`${router.path}?${q}`);
  }

  function exitPreview() {
    if (pushedPreview) {
      history.back();
      return;
    }
    const q = new URLSearchParams(router.search);
    q.delete('preview');
    router.go(`${router.path}${q.size ? `?${q}` : ''}`, { replace: true });
  }

  /** A paper checklist of this revision (a draft as it is now), through the browser's print/PDF. */
  function exportPdf() {
    if (!rev || !proc) return;
    feedback.attempt(() =>
      printChecklist({
        title: proc!.title,
        description: proc!.description ?? '',
        letter: rev!.letter,
        content: previewContent(),
        lockedMs: rev!.state === 'locked' ? rev!.locked_ms : null,
        hash: rev!.content_hash ?? null,
      }),
    );
  }

  const restartPreview = () => (preview = { content: previewContent(), key: uuidv7() });

  $effect(() => {
    if (!previewing) pushedPreview = false;
    // Opened straight on a preview address (a reload): there's no snapshot to show, so edit instead.
    else if (!preview && rev) untrack(exitPreview);
  });

  const menu = $derived.by((): MenuItem[] => {
    if (!rev) return [];
    return [
      { label: 'Preview as a run', hidden: isDraft, onselect: openPreview },
      { label: 'Version history', hidden: !isDraft, onselect: () => editor?.openHistory() },
      { label: 'Import steps from another procedure', hidden: !isDraft || !canEdit, onselect: () => editor?.openImport() },
      { label: 'Paste steps', hidden: !isDraft || !canEdit, onselect: () => editor?.paste() },
      { label: 'Copy all steps', hidden: isDraft, onselect: () => feedback.attempt(() => copyNodes(rev!.content.steps)).then(() => toast('Copied all steps')) },
      { label: 'Export…', onselect: () => (exporting = true) },
      { label: 'Export as PDF checklist', onselect: exportPdf },
      { label: 'New revision', hidden: isDraft || !canEdit || hasActiveDraft || latest?.id !== rev.id, onselect: newRevision },
      { label: rev.inactive ? 'Reactivate revision' : 'Mark revision inactive', hidden: !canEdit, danger: !rev.inactive, onselect: toggleInactive },
    ];
  });
</script>

{#if noAccess}
  <NoAccess kind="procedure" {id} />
{:else if notFound}
  <section class="card narrow stack">
    <h1>Revision not found</h1>
    <p>This procedure has no Rev {letter}.</p>
    <a class="button" href={`/p/${id}`} onclick={navigate}>Go to the procedure</a>
  </section>
{:else if proc && rev}
  {#if previewing && preview}
    {#key preview.key}
      <Run
        id={preview.key}
        preview={{ content: preview.content, procedureId: proc.id, procedureTitle: proc.title, letter: rev.letter, draft: isDraft, onexit: exitPreview, onrestart: restartPreview }}
      />
    {/key}
  {/if}
  <section class="stack" hidden={previewing && !!preview}>
    <PageHeader title={proc.title}>
      {#snippet crumbs()}
        <Breadcrumb category={proc!.category_id} workspace={proc!.workspace} trail={[{ href: `/p/${proc!.id}`, label: proc!.title }]} />
      {/snippet}
      {#snippet status()}
        <label class="rev-switch">
          <span class="sr-only">Revision</span>
          <select value={rev!.letter} onchange={(e) => router.go(`/p/${id}/rev/${(e.currentTarget as HTMLSelectElement).value}`)}>
            {#each [...proc!.revisions].reverse() as r (r.id)}<option value={r.letter}>Rev {r.letter}{r.state === 'draft' ? ' · Draft' : ''}{r.inactive ? ' · Inactive' : ''}</option>{/each}
          </select>
        </label>
        <span class="tag" class:tag-draft={isDraft} class:tag-locked={!isDraft}>{isDraft ? 'Draft' : 'Locked'}</span>
        {#if rev!.inactive}<span class="tag">Inactive</span>{/if}
        {#if rev!.superseded_by}<span class="tag tag-muted">Superseded by Rev {rev!.superseded_by}</span>{/if}
      {/snippet}
      {#snippet meta()}
        {#if proc!.code}<span class="mono" data-testid="procedure-number">{procedureNumber(proc!.code, rev!.letter)}</span>{" · "}{/if}
        {#if isDraft}
          Started {formatTime(rev!.created_ms)} · <span class:muted={saveText !== 'All changes saved'}>{saveText}</span>
        {:else}
          Locked {formatTime(rev!.locked_ms)} · <span title={rev!.content_hash ?? ''}>Fingerprint {rev!.content_hash?.slice(7, 19)}</span>
        {/if}
      {/snippet}
      {#snippet actions()}
        {#if isDraft && canEdit}
          {#if rev!.inactive}<span class="muted small">Reactivate this draft to lock it</span>
          {:else if !connection.online}<span class="muted small">Reconnect to lock</span>{/if}
          <button class="button" onclick={openPreview} title="See and try this draft exactly as a run of it will look. Nothing is saved.">Preview run</button>
          <!-- An empty draft's first job is a step, not locking: Lock isn't the loud button until there is one. -->
          <button class="button" class:primary={stepCount > 0} disabled={rev!.inactive || !connection.online} onclick={lock}>Lock Rev {rev!.letter}</button>
        {:else if !isDraft && canEdit && !rev!.inactive}
          <button class="button primary" onclick={() => (startRun = true)}>Start run</button>
        {/if}
        <Menu items={menu} />
      {/snippet}
    </PageHeader>
    {#if lockProblem}
      <div class="notice notice-error row wrap" role="alert">
        <span class="grow"><strong>Rev {rev?.letter} isn’t locked yet.</strong> {lockProblem}</span>
        {#if problemStep}<button class="button" onclick={() => editor?.showStep(problemStep!)}>Go to step {problemStep}</button>{/if}
        <button class="button" onclick={() => (lockProblem = null)}>Dismiss</button>
      </div>
    {/if}

    {#if !isDraft && canEdit}
      <!-- A new user's first question on a locked revision: how do I change it? -->
      <div class="banner row wrap">
        <span class="grow">Locked revisions can’t change. Edits go into a new revision.</span>
        {#if activeDraft}
          <a class="button" href={`/p/${id}/rev/${activeDraft.letter}`} onclick={navigate}>Edit draft Rev {activeDraft.letter}</a>
        {:else if latest?.id === rev.id && !rev.inactive}
          <button class="button" onclick={newRevision}>Start a new revision</button>
        {/if}
      </div>
    {/if}

    {#if isDraft && !connection.online}
      <!-- EDIT-16: drafts are edited online only; offline, show the copy saved on this device. -->
      <p class="banner" role="status">You're offline. Drafts can only be edited online, so this is the last copy saved on this device, read-only until you reconnect.</p>
      <RevisionView content={rev.content} />
    {:else if isDraft && conn}
      {#key conn}
        <Editor bind:this={editor} bind:stepCount {conn} procedureId={proc.id} revisionId={rev.id} workspaceId={proc.workspace?.id ?? null} />
      {/key}
    {:else}
      <section class="stack-tight" aria-labelledby="rev-runs-h">
        <div class="row wrap">
          <h2 id="rev-runs-h" class="grow">Runs of Rev {rev.letter}</h2>
          {#if runs && runs.length}<a class="small" href={`/p/${id}?rev=${rev.letter}`} onclick={navigate}>All runs and filters</a>{/if}
        </div>
        {#if runs}
          <RunList {runs} empty={canEdit && !rev.inactive ? `No runs of Rev ${rev.letter} yet. Use Start run to begin one.` : `No runs of Rev ${rev.letter} yet.`} />
        {:else}
          <p class="muted small">Loading runs…</p>
        {/if}
      </section>
      <RevisionParts content={rev.content} workspaceId={proc.workspace?.id ?? null} />
      <h2>Steps</h2>
      <RevisionView content={rev.content} />
    {/if}
  </section>

  <ExportDialog bind:open={exporting} title={`Export Rev ${rev.letter}`} run={(f) => exportRevision(rev!, proc!.description ?? '', f)} />
  {#if !isDraft}
    <StartRunDialog bind:open={startRun} procedure={proc} revision={rev} />
  {/if}
{:else}
  <p class="muted">Loading…</p>
{/if}
