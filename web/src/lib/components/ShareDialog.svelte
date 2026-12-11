<script lang="ts">
  import { sharing, type Kind, type NewShare, type ShareEntry, type Shares, type WsInfo } from '../api';
  import { navigate } from '../router.svelte';
  import { current } from '../workspace/current.svelte';
  import { session } from '../session.svelte';
  import Dialog from './Dialog.svelte';
  import { confirmAction, toast } from '../ui/feedback.svelte';

  let {
    open = $bindable(false),
    kind,
    id,
    name,
    workspace = null,
    onchange,
  }: { open: boolean; kind: Kind; id: string; name: string; workspace?: WsInfo | null; onchange?: () => void } = $props();

  // Who else can see it: everyone in its workspace, at their workspace role (WS-04).
  const wsMembers = $derived(workspace ? current.list?.find((w) => w.id === workspace.id)?.members : undefined);

  let shares = $state<Shares | null>(null);
  let error = $state('');
  let busy = $state(false);
  let email = $state('');
  let role = $state<'viewer' | 'editor'>('viewer');
  let newOwner = $state('');

  const orgGrant = $derived(shares?.grants.find((g) => g.kind === 'org'));
  const everyoneGrant = $derived(shares?.grants.find((g) => g.kind === 'everyone'));
  const people = $derived(shares?.grants.filter((g) => g.kind === 'user' || g.kind === 'email') ?? []);
  const isOwner = $derived(shares?.owner.id === session.me?.id);

  $effect(() => {
    if (open) load();
  });

  async function run(task: () => Promise<Shares | void>) {
    busy = true;
    error = '';
    try {
      const result = await task();
      if (result) shares = result;
      onchange?.();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  const load = () => run(() => sharing.list(kind, id));
  const add = (share: NewShare) => run(() => sharing.add(kind, id, share));

  function addPerson(e: SubmitEvent) {
    e.preventDefault();
    const target = email.trim();
    if (!target) return;
    run(async () => {
      const result = await sharing.add(kind, id, { kind: 'email', email: target, role });
      email = '';
      return result;
    });
  }

  function changeRole(g: ShareEntry, next: 'viewer' | 'editor') {
    if (g.kind === 'org') return;
    const target = g.kind === 'user' ? g.detail : g.subject_id;
    return add({ kind: 'email', email: target, role: next });
  }

  async function remove(g: ShareEntry) {
    if (!(await confirmAction({ title: `Remove ${g.label}?`, message: `They will lose access to "${name}" right away.`, confirmLabel: 'Remove access', danger: true }))) return;
    run(() => sharing.remove(kind, id, g.id));
  }

  // WS-11: org-wide sharing was replaced by workspaces. An old org grant keeps working and can be removed.
  async function removeOrg() {
    if (!orgGrant) return;
    if (!(await confirmAction({ title: `Stop sharing with ${orgGrant.label}?`, message: 'Org-wide sharing has been replaced by workspaces, so it can’t be turned back on.', confirmLabel: 'Remove', danger: true }))) return;
    run(() => sharing.remove(kind, id, orgGrant.id));
  }

  function toggleEveryone(on: boolean) {
    if (on) add({ kind: 'everyone' });
    else if (everyoneGrant) run(() => sharing.remove(kind, id, everyoneGrant.id));
  }

  async function transfer(e: SubmitEvent) {
    e.preventDefault();
    const target = newOwner.trim();
    if (!target) return;
    const ok = await confirmAction({
      title: 'Transfer ownership?',
      message: `${target} will own "${name}". You'll keep editor access, but only they can transfer it again.`,
      confirmLabel: 'Transfer',
      danger: true,
    });
    if (!ok) return;
    run(async () => {
      const result = await sharing.transfer(kind, id, target);
      newOwner = '';
      return result;
    });
  }
</script>

<Dialog bind:open title={`Share "${name}"`}>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if shares}
    <form class="row wrap" onsubmit={addPerson}>
      <label class="grow">
        <span class="sr-only">Email address</span>
        <input type="email" bind:value={email} placeholder="Add people by email" autocomplete="off" autocapitalize="off" />
      </label>
      <label>
        <span class="sr-only">Role</span>
        <select bind:value={role}>
          <option value="viewer">Viewer</option>
          <option value="editor">Editor</option>
        </select>
      </label>
      <button class="button primary" disabled={busy}>Share</button>
    </form>

    <h3>People with access</h3>
    <ul class="list">
      <li class="row wrap">
        <div class="grow">
          <div>{shares.owner.display_name}</div>
          <div class="muted small">{shares.owner.email}</div>
        </div>
        <span class="muted small">Owner</span>
      </li>
      {#if workspace && !workspace.personal}
        <li class="row wrap">
          <div class="grow">
            <div>Everyone in {workspace.name}{wsMembers ? ` (${wsMembers} member${wsMembers === 1 ? '' : 's'})` : ''}</div>
            <div class="muted small">Through the workspace, each at their workspace role.{#if workspace.role === 'admin'} <a href={`/w/${workspace.id}/members`} onclick={(e) => ((open = false), navigate(e))}>Manage members</a>{/if}</div>
          </div>
          <span class="muted small">Workspace</span>
        </li>
      {/if}
      {#each people as g (g.id)}
        <li class="row wrap">
          <div class="grow">
            <div>{g.label}</div>
            <div class="muted small">{g.detail}</div>
          </div>
          <label>
            <span class="sr-only">Role for {g.label}</span>
            <select value={g.role} disabled={busy} onchange={(e) => changeRole(g, (e.currentTarget as HTMLSelectElement).value as 'viewer' | 'editor')}>
              <option value="viewer">Viewer</option>
              <option value="editor">Editor</option>
            </select>
          </label>
          <button class="button" disabled={busy} onclick={() => remove(g)}>Remove</button>
        </li>
      {/each}
    </ul>

    <h3>General access</h3>
    {#if orgGrant}
      <div class="row wrap">
        <span class="grow">Everyone in {orgGrant.label} can {orgGrant.role === 'editor' ? 'edit' : 'view'}</span>
        <button class="button" disabled={busy} onclick={removeOrg}>Remove</button>
      </div>
      <p class="muted small">Sharing with a whole organization has been replaced by workspaces. To work with a team, add them to a workspace.</p>
    {/if}
    <label class="row">
      <input type="checkbox" checked={!!everyoneGrant} disabled={busy} onchange={(e) => toggleEveryone((e.currentTarget as HTMLInputElement).checked)} />
      Anyone with the link who signs in can view
    </label>
    <div class="row wrap">
      <button
        type="button"
        class="button"
        onclick={async () => {
          const url = `${location.origin}/${kind === 'folder' ? 'f' : 'p'}/${id}`;
          try {
            await navigator.clipboard.writeText(url);
            toast('Link copied');
          } catch {
            toast(url);
          }
        }}>Copy link</button
      >
      <span class="muted small">People need access (above) to open it.</span>
    </div>

    <p class="notice small">
      Photos taken in runs keep all their metadata, including GPS location. Anyone who can view this {kind} can see where its photos were
      taken.
    </p>

    {#if isOwner}
      <form class="stack" onsubmit={transfer}>
        <h3>Transfer ownership</h3>
        <div class="row wrap">
          <label class="grow">
            <span class="sr-only">New owner's email</span>
            <input type="email" bind:value={newOwner} placeholder="New owner's email" autocomplete="off" autocapitalize="off" />
          </label>
          <button class="button" disabled={busy}>Transfer</button>
        </div>
      </form>
    {/if}
  {:else if !error}
    <p class="muted">Loading…</p>
  {/if}
</Dialog>
