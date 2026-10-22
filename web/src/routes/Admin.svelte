<script lang="ts">
  import { onMount } from 'svelte';
  import { admin, type AdminUser, type Org } from '../lib/api';
  import { session } from '../lib/session.svelte';
  import { confirmAction } from '../lib/ui/feedback.svelte';

  let orgs = $state<Org[]>([]);
  let users = $state<AdminUser[]>([]);
  let error = $state('');
  let query = $state('');

  let newName = $state('');
  let newDomains = $state('');
  let domainInputs = $state<Record<string, string>>({});
  let renaming = $state<Record<string, string>>({});

  async function run(task: () => Promise<void>) {
    error = '';
    try {
      await task();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  const loadOrgs = () =>
    run(async () => {
      orgs = await admin.orgs();
    });
  const loadUsers = () =>
    run(async () => {
      users = await admin.users(query);
    });

  onMount(() => {
    loadOrgs();
    loadUsers();
  });

  function replaceOrg(o: Org) {
    orgs = orgs.map((x) => (x.id === o.id ? o : x));
  }

  function createOrg(e: SubmitEvent) {
    e.preventDefault();
    const domains = newDomains.split(/[\s,]+/).filter(Boolean);
    run(async () => {
      const o = await admin.createOrg(newName, domains);
      orgs = [...orgs, o].sort((a, b) => a.name.localeCompare(b.name));
      newName = '';
      newDomains = '';
    });
  }

  function addDomain(e: SubmitEvent, org: Org) {
    e.preventDefault();
    const d = (domainInputs[org.id] ?? '').trim();
    if (!d) return;
    run(async () => {
      replaceOrg(await admin.addDomain(org.id, d));
      domainInputs[org.id] = '';
    });
  }

  async function removeDomain(org: Org, domain: string) {
    const ok = await confirmAction({
      title: `Remove ${domain}?`,
      message: `People on ${domain} will leave ${org.name} and lose its org-wide access.`,
      confirmLabel: 'Remove domain',
      danger: true,
    });
    if (!ok) return;
    run(async () => replaceOrg(await admin.removeDomain(org.id, domain)));
  }

  function rename(e: SubmitEvent, org: Org) {
    e.preventDefault();
    const name = renaming[org.id];
    if (name === undefined) return;
    run(async () => {
      replaceOrg(await admin.renameOrg(org.id, name));
      delete renaming[org.id];
    });
  }

  async function toggleAdmin(u: AdminUser) {
    const ok = await confirmAction({
      title: u.is_admin ? `Revoke admin from ${u.display_name}?` : `Make ${u.display_name} an admin?`,
      message: u.is_admin ? `${u.email} will no longer manage organizations.` : `${u.email} will be able to manage organizations and admins. Admins get no access to anyone's procedures.`,
      confirmLabel: u.is_admin ? 'Revoke admin' : 'Make admin',
      danger: u.is_admin,
    });
    if (!ok) return;
    run(async () => {
      const updated = await admin.setAdmin(u.id, !u.is_admin);
      users = users.map((x) => (x.id === u.id ? updated : x));
    });
  }
</script>

{#if !session.me?.is_admin}
  <section class="card narrow stack">
    <h1>Admin</h1>
    <p>You need to be an admin to see this page.</p>
  </section>
{:else}
  <section class="stack">
    <h1>Admin</h1>
    <p class="muted">Admins manage organizations and other admins. Being an admin doesn't give access to anyone's procedures.</p>

    {#if error}
      <p class="card error" role="alert">{error}</p>
    {/if}

    <h2>Organizations</h2>
    <p class="muted">Anyone whose Google email is on one of an org's domains is a member. Domains match exactly.</p>

    {#each orgs as org (org.id)}
      <article class="card stack">
        {#if renaming[org.id] !== undefined}
          <form class="row wrap" onsubmit={(e) => rename(e, org)}>
            <label class="grow">
              <span class="sr-only">Org name</span>
              <input bind:value={renaming[org.id]} maxlength="200" required />
            </label>
            <button class="button primary">Save</button>
            <button type="button" class="button" onclick={() => delete renaming[org.id]}>Cancel</button>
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
          <button class="button">Add domain</button>
        </form>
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
      <div><button class="button primary">Create organization</button></div>
    </form>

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
        <input type="search" bind:value={query} placeholder="Search by name or email" />
      </label>
      <button class="button">Search</button>
    </form>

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
