<script lang="ts">
  import { onDestroy } from 'svelte';
  import * as Y from 'yjs';
  import { isNoAccess, library, type ProcedureDetail } from '../lib/api';
  import Breadcrumb from '../lib/components/Breadcrumb.svelte';
  import ExportDialog from '../lib/components/ExportDialog.svelte';
  import Menu, { type MenuItem } from '../lib/components/Menu.svelte';
  import NoAccess from '../lib/components/NoAccess.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import RevisionView from '../lib/components/RevisionView.svelte';
  import StartRunDialog from '../lib/components/StartRunDialog.svelte';
  import { connection } from '../lib/connection.svelte';
  import { copyNodes } from '../lib/editor/clipboard';
  import { exportRevision } from '../lib/exchange';
  import { DraftConnection, draftSocketUrl } from '../lib/editor/connection';
  import Editor from '../lib/editor/Editor.svelte';
  import { revisionApi, type RevisionDetail } from '../lib/editor/revisions';
  import { navigate, router } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';
  import { formatTime } from '../lib/time';
  import { confirmAction, feedback, toast } from '../lib/ui/feedback.svelte';

  // SHR-04: /p/{id}/rev/{letter}.
  let { id, letter }: { id: string; letter: string } = $props();

  let proc = $state<ProcedureDetail | null>(null);
  let rev = $state<RevisionDetail | null>(null);
  let noAccess = $state(false);
  let notFound = $state(false);
  let conn = $state<DraftConnection | null>(null);
  let editor: Editor | undefined = $state();
  let startRun = $state(false);
  let exporting = $state(false);

  const canEdit = $derived(proc !== null && proc.role !== 'viewer');
  const isDraft = $derived(rev?.state === 'draft');
  const latest = $derived(proc?.revisions.at(-1));
  const hasActiveDraft = $derived(proc?.revisions.some((r) => r.state === 'draft' && !r.inactive) ?? false);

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
    const res = await feedback.attempt(() => revisionApi.lock(rev!.id));
    if (res) {
      toast(`Rev ${res.letter} is locked`);
      await load();
    }
  }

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

  const menu = $derived.by((): MenuItem[] => {
    if (!rev) return [];
    return [
      { label: 'Version history', hidden: !isDraft, onselect: () => editor?.openHistory() },
      { label: 'Import steps from another procedure', hidden: !isDraft || !canEdit, onselect: () => editor?.openImport() },
      { label: 'Paste steps', hidden: !isDraft || !canEdit, onselect: () => editor?.paste() },
      { label: 'Copy all steps', hidden: isDraft, onselect: () => feedback.attempt(() => copyNodes(rev!.content.steps)).then(() => toast('Copied all steps')) },
      { label: 'Export…', onselect: () => (exporting = true) },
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
  <section class="stack">
    <PageHeader title={proc.title}>
      {#snippet crumbs()}
        <Breadcrumb crumbs={proc!.breadcrumb} ownedByMe={proc!.owner_id === session.me?.id} trail={[{ href: `/p/${proc!.id}`, label: proc!.title }]} />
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
        {#if isDraft}
          Started {formatTime(rev!.created_ms)} · Changes save automatically
        {:else}
          Locked {formatTime(rev!.locked_ms)} · <span title={rev!.content_hash ?? ''}>Fingerprint {rev!.content_hash?.slice(7, 19)}</span>
        {/if}
      {/snippet}
      {#snippet actions()}
        {#if isDraft && canEdit}
          <button class="button primary" disabled={rev!.inactive || !connection.online} onclick={lock}>Lock Rev {rev!.letter}</button>
        {:else if !isDraft && canEdit && !rev!.inactive}
          <button class="button primary" onclick={() => (startRun = true)}>Start run</button>
        {/if}
        <Menu items={menu} />
      {/snippet}
    </PageHeader>

    {#if isDraft && !connection.online}
      <!-- EDIT-16: drafts are edited online only; offline, show the copy saved on this device. -->
      <p class="banner" role="status">You're offline. Drafts can only be edited online, so this is the last copy saved on this device, read-only until you reconnect.</p>
      <RevisionView content={rev.content} />
    {:else if isDraft && conn}
      {#key conn}
        <Editor bind:this={editor} {conn} procedureId={proc.id} revisionId={rev.id} />
      {/key}
    {:else}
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
