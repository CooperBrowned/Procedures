<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import { isNoAccess, library, type Activity, type ProcedureDetail } from '../lib/api';
  import Breadcrumb from '../lib/components/Breadcrumb.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import Icon from '../lib/components/Icon.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import Menu, { type MenuItem } from '../lib/components/Menu.svelte';
  import MoveDialog from '../lib/components/MoveDialog.svelte';
  import FileDialog from '../lib/components/FileDialog.svelte';
  import FiltersMenu from '../lib/components/FiltersMenu.svelte';
  import { procedureNumber } from '../lib/numbers';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import NoAccess from '../lib/components/NoAccess.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import RunList from '../lib/components/RunList.svelte';
  import ShareDialog from '../lib/components/ShareDialog.svelte';
  import SortSelect from '../lib/components/SortSelect.svelte';
  import StartRunDialog from '../lib/components/StartRunDialog.svelte';
  import { revisionApi } from '../lib/editor/revisions';
  import { RUN_SORTS, runsApi, type RunFilters, type RunSummary } from '../lib/run/api';
  import { navigate, router } from '../lib/router.svelte';
  import { keepOffline } from '../lib/offline/keep.svelte';
  import { session } from '../lib/session.svelte';
  import { formatTime } from '../lib/time';
  import { confirmAction, feedback } from '../lib/ui/feedback.svelte';
  import { setParam } from '../lib/urlstate';

  let { id }: { id: string } = $props();

  let proc = $state<ProcedureDetail | null>(null);
  let noAccess = $state(false);
  let runs = $state<RunSummary[] | null>(null);
  // RUN-08 filters, kept in the URL so coming back from a run keeps them.
  const filters = $derived<RunFilters>({
    state: (router.param('state') ?? '') as RunFilters['state'],
    issues: router.param('issues') === '1',
    showInactive: router.param('inactive') === '1',
    revision: router.param('rev') ?? '',
    assignee: router.param('assignee') ?? '',
    sort: router.param('sort') ?? '',
  });
  // UI-08: within one procedure the serial order reads by revision, then run number.
  const runSorts = RUN_SORTS.map((o) => (o.value === 'serial' ? { ...o, label: 'By revision and run number' } : o));
  let loadError = $state('');
  let activity = $state<Activity[] | null>(null);
  let dialogs = $state({ share: false, move: false, rename: false, describe: false, startRun: false, file: false });
  let description = $state('');

  const canEdit = $derived(proc !== null && proc.role !== 'viewer');
  const isOwner = $derived(proc?.owner_id === session.me?.id);
  const draft = $derived(proc?.revisions.find((r) => r.state === 'draft' && !r.inactive));
  const latestLocked = $derived(proc ? [...proc.revisions].reverse().find((r) => r.state === 'locked' && !r.inactive) : undefined);
  const newestLocked = $derived(proc ? [...proc.revisions].reverse().find((r) => r.state === 'locked') : undefined);
  const recentRevs = $derived(proc ? [...proc.revisions].reverse().filter((r) => (r.state === 'draft' && !r.inactive) || r.id === (latestLocked ?? newestLocked)?.id) : []);
  const olderRevs = $derived(proc ? [...proc.revisions].reverse().filter((r) => !recentRevs.includes(r)) : []);

  async function load() {
    try {
      proc = await library.procedure(id);
      noAccess = false;
      loadError = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else loadError = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void id;
    activity = null;
    savedFirst(load);
  });
  $effect(() => {
    library.viewed(id);
  });

  $effect(() => {
    const f = { ...filters };
    if (!proc) return;
    savedFirst(() =>
      runsApi
        .list(id, f)
        .then((r) => (runs = r))
        .catch(() => (runs = [])),
    );
  });

  async function newRevision() {
    const res = await feedback.attempt(() => revisionApi.create(id));
    if (res) router.go(`/p/${id}/rev/${res.letter}`);
  }

  async function editLocked() {
    const from = latestLocked!.letter;
    const next = from.length === 1 && from < 'Z' ? `Rev ${String.fromCharCode(from.charCodeAt(0) + 1)}` : 'a new revision';
    const ok = await confirmAction({
      title: `Start ${next}?`,
      message: `Rev ${from} is locked, so changes go into a new revision. Runs keep using Rev ${from} until ${next} is locked.`,
      confirmLabel: next === 'a new revision' ? 'Start revision' : `Start ${next}`,
    });
    if (ok) await newRevision();
  }

  async function toggleInactive() {
    if (!proc) return;
    const next = !proc.inactive;
    const ok = await confirmAction({
      title: next ? `Mark "${proc.title}" inactive?` : `Reactivate "${proc.title}"?`,
      message: next ? 'It will be hidden from lists and search. Nothing is deleted and you can reactivate it any time.' : 'It will show up in lists and search again.',
      confirmLabel: next ? 'Mark inactive' : 'Reactivate',
      danger: next,
    });
    if (ok && (await feedback.attempt(() => library.update('procedure', id, { inactive: next })))) await load();
  }

  async function saveDescription(e: SubmitEvent) {
    e.preventDefault();
    if (await feedback.attempt(() => library.update('procedure', id, { description }))) {
      dialogs.describe = false;
      await load();
    }
  }

  const menu = $derived.by((): MenuItem[] => [
    { label: 'Share', hidden: !canEdit, onselect: () => (dialogs.share = true) },
    { label: 'Category…', hidden: !canEdit || !proc?.workspace?.role, onselect: () => (dialogs.file = true) },
    { label: 'Move to another workspace', hidden: !canEdit, onselect: () => (dialogs.move = true) },
    { label: 'Rename', hidden: !canEdit, onselect: () => (dialogs.rename = true) },
    {
      label: 'Edit description',
      hidden: !canEdit,
      onselect: () => {
        description = proc?.description ?? '';
        dialogs.describe = true;
      },
    },
    { label: 'New revision', hidden: !canEdit || !!draft || !latestLocked, onselect: newRevision },
    keepOffline.item('procedures', proc?.id),
    { label: proc?.inactive ? 'Reactivate' : 'Mark inactive', hidden: !canEdit, danger: !proc?.inactive, onselect: toggleInactive },
    { label: 'Show inactive runs', current: filters.showInactive, divider: true, onselect: () => setParam('inactive', filters.showInactive ? null : '1') },
  ]);

  const actionLabel: Record<string, string> = {
    'procedure.created': 'created the procedure',
    'procedure.renamed': 'renamed it',
    'procedure.described': 'edited the description',
    'procedure.moved': 'moved it',
    'procedure.filed': 'changed its category',
    'procedure.inactive_set': 'marked it inactive',
    'procedure.reactivated': 'reactivated it',
    'revision.created': 'started a revision',
    'revision.locked': 'locked a revision',
    'revision.inactive_set': 'marked a revision inactive',
    'revision.reactivated': 'reactivated a revision',
    'share.granted': 'changed sharing',
    'share.revoked': 'removed someone’s access',
    'ownership.transferred': 'transferred ownership',
    'access.dismissed': 'dismissed an access request',
    'run.created': 'started a run',
    'run.completed': 'completed a run',
    'run.inactive_set': 'changed a run’s active state',
    'run.assigned': 'assigned a run',
    'run.unassigned': 'unassigned a run',
    'sync.rejected': 'had a run change rejected',
  };
  const details = (a: Activity) => {
    try {
      const d = JSON.parse(a.details_json);
      return d.letter ? ` (Rev ${d.letter})` : '';
    } catch {
      return '';
    }
  };
</script>

{#if noAccess}
  <NoAccess kind="procedure" {id} />
{:else if proc}
  <section class="stack">
    <PageHeader title={proc.title}>
      {#snippet crumbs()}<Breadcrumb category={proc!.category_id} workspace={proc!.workspace} />{/snippet}
      {#snippet status()}{#if proc!.inactive}<span class="tag">Inactive</span>{/if}{/snippet}
      {#snippet meta()}
        {#if proc!.code}<span class="mono" data-testid="procedure-number">{procedureNumber(proc!.code, (latestLocked ?? draft)?.letter)}</span>{" · "}{/if}Owner: {proc!.owner_name} · Your access: {proc!.role}
        {#if proc!.former_codes.length}<span class="small muted" title="Its numbers in workspaces it was moved from; they still find it"> · was <span class="mono">{proc!.former_codes.join(', ')}</span></span>{/if}
      {/snippet}
      {#snippet actions()}
        {#if canEdit && latestLocked}
          <button class="button primary" onclick={() => (dialogs.startRun = true)}>Start run</button>
        {/if}
        {#if draft}
          <a class="button" class:primary={!latestLocked && canEdit} href={`/p/${proc!.id}/rev/${draft.letter}`} onclick={navigate}>
            {canEdit ? 'Edit' : 'View'} draft Rev {draft.letter}
          </a>
        {:else if canEdit && latestLocked}
          <!-- "I want to change this" looks for Edit (edit-a-locked-procedure.md); it starts the next revision. -->
          <button class="button" onclick={editLocked}>Edit</button>
        {/if}
        <Menu items={menu} />
      {/snippet}
    </PageHeader>

    {#if proc.description}<p class="pre">{proc.description}</p>{/if}

    <h2>Revisions</h2>
    {#snippet revItem(r: NonNullable<typeof proc>['revisions'][number])}
        <li>
          <a class="item" href={`/p/${proc!.id}/rev/${r.letter}`} onclick={navigate}>
            <span class="item-icon rev-icon" class:is-draft={r.state === 'draft'}>{r.letter}</span>
            <span class="item-text">
              <span class="item-title-line">
                <span class="item-name">Rev {r.letter}</span>
                {#if r.state === 'draft'}<span class="tag tag-draft">Draft</span>{:else}<span class="tag tag-locked">Locked</span>{/if}
                {#if r.inactive}<span class="tag">Inactive</span>{/if}
              </span>
              <span class="item-meta">{r.state === 'draft' ? `Draft started ${formatTime(r.created_ms)}` : `Locked ${formatTime(r.locked_ms)}`}</span>
            </span>
            <span class="chevron"><Icon name="chevron" size={18} /></span>
          </a>
        </li>
    {/snippet}
    <!-- The newest revisions (the draft, if any, and the latest locked one) show; older ones fold away. -->
    <ul class="items card">
      {#each recentRevs as r (r.id)}{@render revItem(r)}{/each}
    </ul>
    {#if olderRevs.length}
      <details class="older-revs">
        <summary class="small">Older revisions ({olderRevs.length})</summary>
        <ul class="items card">
          {#each olderRevs as r (r.id)}{@render revItem(r)}{/each}
        </ul>
      </details>
    {/if}

    <h2>Runs</h2>
    <div class="row wrap toolbar">
      <span class="grow"></span>
      <FiltersMenu count={(filters.revision ? 1 : 0) + (filters.state ? 1 : 0) + (filters.assignee ? 1 : 0) + (filters.issues ? 1 : 0)}>
        <label>
          Revision
          <select value={filters.revision} onchange={(e) => setParam('rev', (e.currentTarget as HTMLSelectElement).value)}>
            <option value="">All revisions</option>
            {#each [...proc.revisions].reverse().filter((r) => r.state === 'locked') as r (r.id)}<option value={r.letter}>Rev {r.letter}</option>{/each}
          </select>
        </label>
        <label>
          State
          <select value={filters.state} onchange={(e) => setParam('state', (e.currentTarget as HTMLSelectElement).value)}>
            <option value="">Open and completed</option>
            <option value="open">Open</option>
            <option value="completed">Completed</option>
          </select>
        </label>
        <label>
          Assigned to
          <select value={filters.assignee} onchange={(e) => setParam('assignee', (e.currentTarget as HTMLSelectElement).value)}>
            <option value="">Anyone</option>
            <option value={session.me?.id}>Me</option>
          </select>
        </label>
        <label class="check-inline"><input type="checkbox" checked={filters.issues} onchange={(e) => setParam('issues', (e.currentTarget as HTMLInputElement).checked ? '1' : null)} /> With issues</label>
      </FiltersMenu>
      <SortSelect options={runSorts} label="Sort runs" value={filters.sort} onchange={(v) => setParam('sort', v)} />
    </div>
    {#if runs}
      <RunList {runs} empty={latestLocked ? 'No runs yet. Start run (above) begins one.' : 'Lock a revision to start running this procedure.'} />
    {:else}
      <p class="muted">Loading…</p>
    {/if}

    <details
      class="card"
      ontoggle={(e) => {
        if ((e.currentTarget as HTMLDetailsElement).open && !activity) library.activity(id).then((a) => (activity = a));
      }}
    >
      <summary>Activity</summary>
      {#if activity}
        <ul class="list activity">
          {#each activity as a (a.id)}
            <li>
              <span>{a.actor_name ?? 'System'} {actionLabel[a.action] ?? a.action}{details(a)}</span>
              <time class="muted small" title={new Date(a.ts_ms).toISOString()}>{formatTime(a.ts_ms)}</time>
            </li>
          {:else}
            <li class="muted">No activity yet.</li>
          {/each}
        </ul>
      {:else}
        <p class="muted">Loading…</p>
      {/if}
    </details>
  </section>

  <ShareDialog bind:open={dialogs.share} kind="procedure" {id} name={proc.title} workspace={proc.workspace} onchange={() => (activity = null)} />
  <MoveDialog bind:open={dialogs.move} kind="procedure" {id} name={proc.title} workspace={proc.workspace} onmoved={load} />
  {#if proc.workspace}
    <FileDialog
      bind:open={dialogs.file}
      workspaceId={proc.workspace.id}
      what="procedure"
      current={proc.category_id}
      onsave={async (c) => {
        await library.update('procedure', id, { category_id: c });
        await load();
      }}
    />
  {/if}
  <StartRunDialog bind:open={dialogs.startRun} procedure={proc} />
  <NameDialog
    bind:open={dialogs.rename}
    title="Rename procedure"
    label="Title"
    initial={proc.title}
    onsubmit={async (name) => {
      await library.update('procedure', id, { name });
      await load();
    }}
  />
  <Dialog bind:open={dialogs.describe} title="Edit description">
    <form class="stack" onsubmit={saveDescription}>
      <label>
        Description
        <textarea bind:value={description} maxlength="2000" rows="5"></textarea>
      </label>
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (dialogs.describe = false)}>Cancel</button>
        <button class="button primary">Save</button>
      </div>
    </form>
  </Dialog>
{:else}
  <LoadState error={loadError} onretry={load} />
{/if}
