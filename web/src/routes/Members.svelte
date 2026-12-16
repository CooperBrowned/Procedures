<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import { isNoAccess, ROLE_HELP, ROLE_LABEL, workspaces, type InviteLink, type Member, type WorkspaceDetail, type WsRole } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';
  import { current } from '../lib/workspace/current.svelte';
  import { formatTime } from '../lib/time';
  import { confirmAction, feedback } from '../lib/ui/feedback.svelte';

  // WS-05..08: members, roles and invite links. Everyone can see who's in a workspace; only
  // admins change it. Admin is only ever given here, by hand, to an existing member (WS-07).
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let members = $state<Member[]>([]);
  let links = $state<InviteLink[]>([]);
  let error = $state('');
  let loadError = $state('');
  let busy = $state(false);

  let email = $state('');
  // add-member-by-email.md: the role last used here is the default (remembered on this device).
  // svelte-ignore state_referenced_locally
  let role = $state<'editor' | 'viewer'>(localStorage.getItem(`procedures.addRole:${id}`) === 'viewer' ? 'viewer' : 'editor');
  let filter = $state('');
  const shown = $derived(
    filter.trim() ? members.filter((m) => `${m.name ?? ''} ${m.email ?? ''}`.toLowerCase().includes(filter.trim().toLowerCase())) : members,
  );

  let linkRole = $state<'editor' | 'viewer'>('viewer');
  let linkDays = $state('7');
  let linkUses = $state('');
  let linkDomain = $state('');
  let newLink = $state<string | null>(null);
  let showOldLinks = $state(false);

  const isAdmin = $derived(ws?.role === 'admin' && !ws.archived);
  const admins = $derived(members.filter((m) => m.role === 'admin' && m.user_id).length);
  const me = $derived(members.find((m) => m.user_id === session.me?.id));
  const liveLinks = $derived(links.filter((l) => linkState(l) === 'active'));
  const oldLinks = $derived(links.filter((l) => linkState(l) !== 'active'));

  async function load() {
    try {
      ws = await workspaces.get(id);
      members = await workspaces.members(id);
      links = ws.role === 'admin' ? await workspaces.invites(id) : [];
      loadError = '';
    } catch (e) {
      loadError = isNoAccess(e) ? 'You’re not a member of this workspace.' : e instanceof Error ? e.message : String(e);
    }
  }
  savedFirst(load);

  async function run(task: () => Promise<void>) {
    busy = true;
    error = '';
    try {
      await task();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  // Several at once: pasted from a spreadsheet or an email, separated by commas, spaces or lines.
  function add(e?: SubmitEvent) {
    e?.preventDefault();
    const targets = [...new Set(email.split(/[\s,;]+/).map((x) => x.trim().replace(/^<|>$/g, '')).filter(Boolean))];
    if (!targets.length) return;
    localStorage.setItem(`procedures.addRole:${id}`, role);
    run(async () => {
      const added: string[] = [];
      const failed: string[] = [];
      for (const t of targets) {
        try {
          members = await workspaces.addMember(id, t, role);
          added.push(t);
        } catch (err) {
          failed.push(`${t}: ${err instanceof Error ? err.message : String(err)}`);
        }
      }
      email = failed.length ? targets.filter((t) => !added.includes(t)).join('\n') : '';
      if (failed.length) error = `Not added: ${failed.join('; ')}`;
      if (added.length) {
        const who = added.length === 1 ? added[0] : `${added.length} people`;
        feedback.toast(`Added ${who}. They aren’t notified: send them the app’s address.`, 'info', {
          label: 'Copy address',
          run: () => navigator.clipboard.writeText(location.origin).then(() => feedback.toast('Address copied')),
        });
      }
    });
  }

  async function changeRole(m: Member, next: WsRole) {
    if (next === 'admin') {
      const ok = await confirmAction({
        title: `Make ${m.name ?? m.email} an admin?`,
        message: 'Admins can add and remove members (including you), create invite links, change the part numbering scheme and archive the workspace.',
        confirmLabel: 'Make admin',
      });
      if (!ok) return load();
    }
    run(async () => {
      members = await workspaces.setRole(id, m.id, next);
    });
  }

  async function remove(m: Member) {
    const self = m.user_id === session.me?.id;
    const ok = await confirmAction({
      title: self ? `Leave ${ws?.name}?` : `Remove ${m.name ?? m.email}?`,
      message: self
        ? 'You’ll lose access to everything in this workspace right away, unless something is shared with you directly.'
        : 'They lose access to everything in this workspace right away, unless something is shared with them directly.',
      confirmLabel: self ? 'Leave' : 'Remove',
      danger: true,
    });
    if (!ok) return;
    run(async () => {
      await workspaces.removeMember(id, m.id);
      if (self) {
        current.forget(id);
        router.go('/', { replace: true });
      }
      else members = members.filter((x) => x.id !== m.id);
    });
  }

  function createLink(e: SubmitEvent) {
    e.preventDefault();
    run(async () => {
      const days = Number(linkDays);
      const uses = Number(linkUses);
      const res = await workspaces.createInvite(id, {
        role: linkRole,
        ...(days > 0 ? { expires_ms: Date.now() + days * 86_400_000 } : {}),
        ...(uses > 0 ? { max_uses: Math.floor(uses) } : {}),
        ...(linkDomain.trim() ? { domain: linkDomain.trim() } : {}),
      });
      newLink = `${location.origin}${res.path}`;
      links = await workspaces.invites(id);
    });
  }

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
      feedback.toast('Link copied');
    } catch {
      feedback.toast(text);
    }
  }

  async function revoke(l: InviteLink) {
    const ok = await confirmAction({ title: 'Turn off this link?', message: 'Nobody else can join with it. People who already joined stay members.', confirmLabel: 'Turn off', danger: true });
    if (!ok) return;
    run(async () => {
      await workspaces.revokeInvite(id, l.id);
      links = await workspaces.invites(id);
    });
  }

  function linkState(l: InviteLink): 'active' | 'revoked' | 'expired' | 'used up' {
    if (l.revoked_ms) return 'revoked';
    if (l.expires_ms !== null && l.expires_ms <= Date.now()) return 'expired';
    if (l.max_uses !== null && l.uses >= l.max_uses) return 'used up';
    return 'active';
  }

  function describe(l: InviteLink): string {
    const parts = [`Joins as ${ROLE_LABEL[l.role].toLowerCase()}`];
    if (l.domain) parts.push(`@${l.domain} only`);
    parts.push(l.max_uses ? `${l.uses} of ${l.max_uses} uses` : `${l.uses} use${l.uses === 1 ? '' : 's'}`);
    if (l.expires_ms) parts.push(`${l.expires_ms <= Date.now() ? 'expired' : 'expires'} ${formatTime(l.expires_ms)}`);
    return parts.join(' · ');
  }

  const canLeave = (m: Member) => m.user_id === session.me?.id && !(m.role === 'admin' && admins <= 1);
  const canRemove = (m: Member) => isAdmin && m.user_id !== session.me?.id && !(m.role === 'admin' && admins <= 1);
</script>

{#if ws && !loadError}
  <section class="stack">
    <PageHeader title="Members" />

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if ws.personal}
      <p class="muted">A personal workspace is just for you, so it has no other members. To work with others, create a team workspace from <a href="/w" onclick={navigate}>All workspaces</a>.</p>
    {/if}

    <details class="card small">
      <summary>What each role can do</summary>
      <dl class="stack-tight">
        {#each ['viewer', 'editor', 'admin'] as const as r (r)}
          <div><dt><strong>{ROLE_LABEL[r]}</strong></dt><dd class="muted">{ROLE_HELP[r]}</dd></div>
        {/each}
      </dl>
      <p class="muted">Someone can also be given more access to a single procedure with its Share button.</p>
    </details>

    {#if isAdmin}
      <form class="row wrap" onsubmit={add}>
        <label class="grow">
          <span class="sr-only">Email addresses</span>
          <textarea
            class="add-emails"
            rows="1"
            bind:value={email}
            placeholder="Add people by email (paste several at once)"
            autocomplete="off"
            autocapitalize="off"
            spellcheck="false"
            onkeydown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey) {
                e.preventDefault();
                add();
              }
            }}
          ></textarea>
        </label>
        <label>
          <span class="sr-only">Role for the person you add</span>
          <select bind:value={role}>
            <option value="editor">Editor</option>
            <option value="viewer">Viewer</option>
          </select>
        </label>
        <button class="button primary" disabled={busy}>Add</button>
      </form>
      <p class="muted small">People who haven’t signed in yet join when they first do. To make someone an admin, add them first, then change their role.</p>
    {/if}

    <div class="row wrap">
      <h2 class="grow">{members.length} member{members.length === 1 ? '' : 's'}</h2>
      {#if members.length > 10}<input type="search" class="member-filter" aria-label="Find a member" placeholder="Find a member" bind:value={filter} />{/if}
    </div>
    {#if filter.trim() && !shown.length}<p class="muted small">No member matches “{filter.trim()}”.</p>{/if}
    <ul class="list card">
      {#each shown as m (m.id)}
        <li class="row wrap">
          <div class="grow">
            <div>{m.name ?? m.email}{#if m.user_id === session.me?.id}{' '}<span class="muted">(you)</span>{/if}</div>
            <div class="muted small">{m.user_id ? m.email : 'Hasn’t signed in yet'}</div>
          </div>
          {#if isAdmin && !(m.role === 'admin' && admins <= 1)}
            <label>
              <span class="sr-only">Role for {m.name ?? m.email}</span>
              <select value={m.role} disabled={busy} onchange={(e) => changeRole(m, (e.currentTarget as HTMLSelectElement).value as WsRole)}>
                <option value="viewer">Viewer</option>
                <option value="editor">Editor</option>
                <option value="admin" disabled={!m.user_id}>Admin</option>
              </select>
            </label>
          {:else}
            <span class="muted small" title={m.role === 'admin' && admins <= 1 ? 'A workspace always keeps at least one admin.' : undefined}>{ROLE_LABEL[m.role]}</span>
          {/if}
          {#if canRemove(m)}
            <button class="button" disabled={busy} onclick={() => remove(m)}>Remove</button>
          {:else if canLeave(m)}
            <button class="button" disabled={busy} onclick={() => remove(m)}>Leave</button>
          {/if}
        </li>
      {/each}
    </ul>
    {#if me?.role === 'admin' && admins <= 1}
      <p class="muted small">You’re the only admin. Make someone else an admin before you can leave.</p>
    {/if}

    {#if isAdmin}
      <h2>Invite links</h2>
      <p class="muted small">
        Anyone signed in who opens an invite link joins straight away with its role. Links never give admin. They don’t let people create an
        account if sign-up is limited to certain email addresses.
      </p>
      <form class="card stack-tight" onsubmit={createLink}>
        <div class="row wrap">
          <label>
            Joins as
            <select bind:value={linkRole}>
              <option value="viewer">Viewer</option>
              <option value="editor">Editor</option>
            </select>
          </label>
          <label>
            Expires after
            <select bind:value={linkDays}>
              <option value="1">1 day</option>
              <option value="7">7 days</option>
              <option value="30">30 days</option>
              <option value="0">Never</option>
            </select>
          </label>
          <label>
            Max uses
            <input type="number" min="1" step="1" bind:value={linkUses} placeholder="No limit" inputmode="numeric" />
          </label>
          <label class="grow">
            Only for email domain
            <input bind:value={linkDomain} placeholder="e.g. umd.edu (optional)" autocomplete="off" autocapitalize="off" />
          </label>
        </div>
        <div class="row"><button class="button primary" disabled={busy}>Create link</button></div>
        {#if newLink}
          <div class="notice row wrap" role="status">
            <code class="grow" style="overflow-wrap: anywhere">{newLink}</code>
            <button type="button" class="button" onclick={() => copy(newLink!)}>Copy</button>
          </div>
          <p class="muted small">Copy it now: for safety, the link isn’t shown again.</p>
        {/if}
      </form>

      {#if liveLinks.length}
        <ul class="list card">
          {#each liveLinks as l (l.id)}
            <li class="row wrap">
              <div class="grow">
                <div>{describe(l)}</div>
                <div class="muted small">Created {formatTime(l.created_ms)}{l.created_by_name ? ` by ${l.created_by_name}` : ''}</div>
              </div>
              <button class="button" disabled={busy} onclick={() => revoke(l)}>Turn off</button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="muted small">No active invite links.</p>
      {/if}
      {#if oldLinks.length}
        <button class="link small" onclick={() => (showOldLinks = !showOldLinks)}>{showOldLinks ? 'Hide' : 'Show'} {oldLinks.length} old link{oldLinks.length === 1 ? '' : 's'}</button>
        {#if showOldLinks}
          <ul class="list card">
            {#each oldLinks as l (l.id)}
              <li class="muted small">{describe(l)} · {linkState(l)}</li>
            {/each}
          </ul>
        {/if}
      {/if}
    {/if}
  </section>
{:else}
  <LoadState error={loadError} onretry={load} />
{/if}
