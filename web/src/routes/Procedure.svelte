<script lang="ts">
  import { isNoAccess, library, type Activity, type ProcedureDetail } from '../lib/api';
  import Breadcrumb from '../lib/components/Breadcrumb.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import MoveDialog from '../lib/components/MoveDialog.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import NoAccess from '../lib/components/NoAccess.svelte';
  import ShareDialog from '../lib/components/ShareDialog.svelte';
  import { formatTime } from '../lib/time';
  import { navigate } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';

  // SHR-04: /p/{id} and /p/{id}/rev/{letter}.
  let { id, letter = null }: { id: string; letter?: string | null } = $props();

  let proc = $state<ProcedureDetail | null>(null);
  let noAccess = $state(false);
  let error = $state('');
  let activity = $state<Activity[] | null>(null);
  let dialogs = $state({ share: false, move: false, rename: false, describe: false });
  let description = $state('');

  const canEdit = $derived(proc !== null && proc.role !== 'viewer');
  const selected = $derived(proc?.revisions.find((r) => r.letter === letter) ?? proc?.revisions.at(-1));

  async function load() {
    try {
      proc = await library.procedure(id);
      noAccess = false;
      error = '';
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }

  $effect(() => {
    void id;
    activity = null;
    load();
  });

  async function loadActivity() {
    activity = await library.activity(id);
  }

  async function toggleInactive() {
    if (!proc) return;
    const next = !proc.inactive;
    const msg = next
      ? `Mark "${proc.title}" inactive? It will be hidden from lists and search, but nothing is deleted and you can reactivate it.`
      : `Reactivate "${proc.title}"?`;
    if (!confirm(msg)) return;
    await library.update('procedure', id, { inactive: next });
    await load();
  }

  async function saveDescription(e: SubmitEvent) {
    e.preventDefault();
    await library.update('procedure', id, { description });
    dialogs.describe = false;
    await load();
  }

  const actionLabel: Record<string, string> = {
    'procedure.created': 'created the procedure',
    'procedure.renamed': 'renamed it',
    'procedure.described': 'edited the description',
    'procedure.moved': 'moved it',
    'procedure.inactive_set': 'marked it inactive',
    'procedure.reactivated': 'reactivated it',
    'revision.created': 'created a revision',
    'share.granted': 'changed sharing',
    'share.revoked': 'removed someone’s access',
    'ownership.transferred': 'transferred ownership',
    'access.dismissed': 'dismissed an access request',
  };
</script>

{#if noAccess}
  <NoAccess kind="procedure" {id} />
{:else if error}
  <p class="card error" role="alert">{error}</p>
{:else if proc}
  <section class="stack">
    <Breadcrumb crumbs={proc.breadcrumb} ownedByMe={proc.owner_id === session.me?.id} />
    <div class="row wrap">
      <h1 class="grow">{proc.title}</h1>
      {#if proc.inactive}<span class="tag">Inactive</span>{/if}
    </div>
    {#if proc.description}<p class="pre">{proc.description}</p>{/if}
    <p class="muted small">Owner: {proc.owner_name} · Your access: {proc.role}</p>

    {#if canEdit}
      <div class="row wrap toolbar">
        <button class="button" onclick={() => (dialogs.share = true)}>Share</button>
        <button class="button" onclick={() => (dialogs.move = true)}>Move</button>
        <button class="button" onclick={() => (dialogs.rename = true)}>Rename</button>
        <button
          class="button"
          onclick={() => {
            description = proc?.description ?? '';
            dialogs.describe = true;
          }}>Edit description</button
        >
        <button class="button" onclick={toggleInactive}>{proc.inactive ? 'Reactivate' : 'Mark inactive'}</button>
      </div>
    {/if}

    <h2>Revisions</h2>
    <ul class="items card">
      {#each [...proc.revisions].reverse() as r (r.id)}
        <li>
          <a class="item" class:current={r.id === selected?.id} href={`/p/${proc.id}/rev/${r.letter}`} onclick={navigate}>
            <span class="rev-letter">Rev {r.letter}</span>
            <span class="grow muted small">
              {r.state === 'draft' ? 'Draft' : `Locked ${formatTime(r.locked_ms)}`}
            </span>
            {#if r.inactive}<span class="tag">Inactive</span>{/if}
          </a>
        </li>
      {/each}
    </ul>

    {#if selected}
      <div class="card stack">
        <h3>Rev {selected.letter} · {selected.state === 'draft' ? 'Draft' : 'Locked'}</h3>
        <p class="muted">The step editor and runs arrive in milestones M4 and M5.</p>
      </div>
    {/if}

    <details
      class="card"
      ontoggle={(e) => {
        if ((e.currentTarget as HTMLDetailsElement).open && !activity) loadActivity();
      }}
    >
      <summary>Activity</summary>
      {#if activity}
        <ul class="list activity">
          {#each activity as a (a.id)}
            <li>
              <span>{a.actor_name ?? 'System'} {actionLabel[a.action] ?? a.action}</span>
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

  <ShareDialog bind:open={dialogs.share} kind="procedure" {id} name={proc.title} onchange={() => (activity = null)} />
  <MoveDialog bind:open={dialogs.move} kind="procedure" {id} name={proc.title} isOwner={proc.owner_id === session.me?.id} onmoved={load} />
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
      <div class="row">
        <button class="button primary">Save</button>
        <button type="button" class="button" onclick={() => (dialogs.describe = false)}>Cancel</button>
      </div>
    </form>
  </Dialog>
{:else}
  <p class="muted">Loading…</p>
{/if}
