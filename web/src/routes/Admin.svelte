<script lang="ts">
  import { onMount } from 'svelte';
  import { admin, type AdminUser, type AdminWorkspace, type Org } from '../lib/api';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import QuotaPanel from '../lib/components/QuotaPanel.svelte';
  import { session } from '../lib/session.svelte';
  import { confirmAction, toast } from '../lib/ui/feedback.svelte';

  let orgs = $state<Org[]>([]);
  let users = $state<AdminUser[]>([]);
  let spaces = $state<AdminWorkspace[]>([]);
  const shared = $derived(spaces.filter((w) => !w.personal));
  const personalCount = $derived(spaces.length - shared.length);
  const mb = (b: number) => `${(b / 1_048_576).toFixed(b < 10_485_760 ? 1 : 0)} MB`;
  // Errors show next to the form they're about, not at the top of a long page.
  let errors = $state<Record<string, string>>({});
  let busy = $state<string | null>(null);
  let query = $state('');
  let searchTimer: ReturnType<typeof setTimeout> | null = null;

  let newName = $state('');
  let newDomains = $state('');
  let domainInputs = $state<Record<string, string>>({});
  let renaming = $state<Record<string, string>>({});

  async function run(where: string, task: () => Promise<void>, done?: string) {
    errors = { ...errors, [where]: '' };
    busy = where;
    try {
      await task();
      if (done) toast(done);
    } catch (e) {
      errors = { ...errors, [where]: e instanceof Error ? e.message : String(e) };
    } finally {
      busy = null;
    }
  }

  const loadWorkspaces = () =>
    run('workspaces', async () => {
      spaces = await admin.workspaces();
    });
  const loadOrgs = () =>
    run('orgs', async () => {
      orgs = await admin.orgs();
    });
  const loadUsers = () =>
    run('users', async () => {
      users = await admin.users(query);
    });

  function onQuery() {
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(loadUsers, 250);
  }

  onMount(() => {
    loadOrgs();
    loadUsers();
    loadWorkspaces();
  });

  function replaceOrg(o: Org) {
    orgs = orgs.map((x) => (x.id === o.id ? o : x));
  }

  function createOrg(e: SubmitEvent) {
    e.preventDefault();
    const domains = newDomains.split(/[\s,]+/).filter(Boolean);
    run(
      'new',
      async () => {
        const o = await admin.createOrg(newName, domains);
        orgs = [...orgs, o].sort((a, b) => a.name.localeCompare(b.name));
        newName = '';
        newDomains = '';
      },
      'Organization created',
    );
  }

  function addDomain(e: SubmitEvent, org: Org) {
    e.preventDefault();
    const d = (domainInputs[org.id] ?? '').trim();
    if (!d) return;
    run(
      org.id,
      async () => {
        replaceOrg(await admin.addDomain(org.id, d));
        domainInputs[org.id] = '';
      },
      `${d} added to ${org.name}`,
    );
  }

  async function removeDomain(org: Org, domain: string) {
    const ok = await confirmAction({
      title: `Remove ${domain}?`,
      message: `People on ${domain} will leave ${org.name} and lose its org-wide access.`,
      confirmLabel: 'Remove domain',
      danger: true,
    });
    if (!ok) return;
    run(org.id, async () => replaceOrg(await admin.removeDomain(org.id, domain)), `${domain} removed`);
  }

  function rename(e: SubmitEvent, org: Org) {
    e.preventDefault();
    const name = renaming[org.id];
    if (name === undefined) return;
    if (!name.trim() || name.trim() === org.name) {
      delete renaming[org.id];
      return;
    }
    run(
      org.id,
      async () => {
        replaceOrg(await admin.renameOrg(org.id, name.trim()));
        delete renaming[org.id];
      },
      'Renamed',
    );
  }

  async function toggleAdmin(u: AdminUser) {
    const ok = await confirmAction({
      title: u.is_admin ? `Revoke admin from ${u.display_name}?` : `Make ${u.display_name} an admin?`,
      message: u.is_admin ? `${u.email} will no longer manage organizations.` : `${u.email} will be able to manage organizations and admins. Admins get no access to anyone's procedures.`,
      confirmLabel: u.is_admin ? 'Revoke admin' : 'Make admin',
      danger: u.is_admin,
    });
    if (!ok) return;
    run(
      'users',
      async () => {
        const updated = await admin.setAdmin(u.id, !u.is_admin);
        users = users.map((x) => (x.id === u.id ? updated : x));
      },
      u.is_admin ? `${u.display_name} is no longer an admin` : `${u.display_name} is now an admin`,
    );
  }
</script>

{#if !session.me?.is_admin}
  <section class="card narrow stack">
    <h1>Admin</h1>
    <p>You need to be an admin to see this page.</p>
  </section>
{:else}
  <section class="stack">
    <PageHeader title="Admin" />
    <p class="muted">Admins manage organizations and other admins. Being an admin doesn't give access to anyone's procedures.</p>

    <QuotaPanel />

    <h2>Organizations</h2>
    <p class="muted">Anyone whose Google email is on one of an org's domains is a member. Domains match exactly.</p>
    {#if errors.orgs}<p class="field-error" role="alert">{errors.orgs}</p>{/if}

    {#each orgs as org (org.id)}
      <article class="card stack">
        {#if renaming[org.id] !== undefined}
          <form class="row wrap" onsubmit={(e) => rename(e, org)}>
            <label class="grow">
              <span class="sr-only">Org name</span>
              <input bind:value={renaming[org.id]} maxlength="200" required />
            </label>
            <button type="button" class="button" onclick={() => delete renaming[org.id]}>Cancel</button>
            <button class="button primary" disabled={busy === org.id}>Save</button>
          </form>
        {:else}
          <div class="row wrap">
            <h3 class="grow">{org.name}</h3>
            <span class="muted">{org.member_count} member{org.member_count === 1 ? '' : 's'}</span>
            <button class="button" onclick={() => (renaming[org.id] = org.name)}>Rename</button>
          </div>
        {/if}

        <ul class="chips" aria-label="Domains of {org.name}">
          {#each org.domains as d (d)}
            <li class="chip">
              <span>{d}</span>
              {#if org.domains.length > 1}
                <button class="chip-remove" aria-label="Remove {d}" onclick={() => removeDomain(org, d)}>×</button>
              {/if}
            </li>
          {/each}
        </ul>

        <form class="row wrap" onsubmit={(e) => addDomain(e, org)}>
          <label class="grow">
            <span class="sr-only">Add a domain to {org.name}</span>
            <input bind:value={domainInputs[org.id]} placeholder="example.edu" autocapitalize="off" spellcheck="false" />
          </label>
          <button class="button" disabled={busy === org.id}>Add domain</button>
        </form>
        {#if errors[org.id]}<p class="field-error" role="alert">{errors[org.id]}</p>{/if}
      </article>
    {/each}

    <form class="card stack" onsubmit={createOrg}>
      <h3>New organization</h3>
      <label>
        Name
        <input bind:value={newName} maxlength="200" required />
      </label>
      <label>
        Domains (comma or space separated)
        <input bind:value={newDomains} placeholder="example.edu, mail.example.edu" required autocapitalize="off" spellcheck="false" />
      </label>
      {#if errors.new}<p class="field-error" role="alert">{errors.new}</p>{/if}
      <div><button class="button primary" disabled={busy === 'new'}>{busy === 'new' ? 'Creating…' : 'Create organization'}</button></div>
    </form>

    <h2>Workspaces</h2>
    <p class="muted">Names, members and photo storage only: admins can’t open a workspace unless they’re a member of it.</p>
    {#if errors.workspaces}<p class="field-error" role="alert">{errors.workspaces}</p>{/if}
    {#if spaces.length}
      <ul class="list card">
        {#each shared as w (w.id)}
          <li class="row wrap">
            <span class="grow">{w.name}{#if w.archived}<span class="muted small"> (archived)</span>{/if}</span>
            <span class="muted small">
              {w.members} member{w.members === 1 ? '' : 's'} · {w.procedures} procedure{w.procedures === 1 ? '' : 's'} · {mb(w.image_bytes)} of photos
            </span>
          </li>
        {:else}
          <li class="muted small">No shared workspaces yet.</li>
        {/each}
      </ul>
      <p class="muted small">
        Plus {personalCount} personal workspace{personalCount === 1 ? '' : 's'} ({spaces.filter((w) => w.personal).reduce((n, w) => n + w.procedures, 0)} procedures,
        {mb(spaces.filter((w) => w.personal).reduce((n, w) => n + w.image_bytes, 0))} of photos).
      </p>
    {/if}

    <h2>Users and admins</h2>
    <form
      class="row wrap"
      onsubmit={(e) => {
        e.preventDefault();
        loadUsers();
      }}
    >
      <label class="grow">
        <span class="sr-only">Search users</span>
        <input type="search" bind:value={query} oninput={onQuery} placeholder="Search by name or email" />
      </label>
      <button class="button">Search</button>
    </form>

    {#if errors.users}<p class="field-error" role="alert">{errors.users}</p>{/if}
    <ul class="card list">
      {#each users as u (u.id)}
        <li class="row wrap">
          <div class="grow">
            <div>{u.display_name}</div>
            <div class="muted small">{u.email}{#if u.org_name}&nbsp;· {u.org_name}{/if}</div>
          </div>
          {#if u.config_admin}
            <span class="muted small">Admin (deploy config)</span>
          {:else}
            <button class="button" class:danger={u.is_admin} onclick={() => toggleAdmin(u)}>
              {u.is_admin ? 'Revoke admin' : 'Make admin'}
            </button>
          {/if}
        </li>
      {:else}
        <li class="muted">No users found.</li>
      {/each}
    </ul>
  </section>
{/if}
