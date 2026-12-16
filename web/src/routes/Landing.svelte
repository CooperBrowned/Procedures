<script lang="ts">
  import { workspaces } from '../lib/api';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { router } from '../lib/router.svelte';
  import { current } from '../lib/workspace/current.svelte';
  import { createPersonalWorkspace, inviteToken } from '../lib/workspace/personal';

  // "/" (docs/ui-flows/navigation.md §5): the workspace last used on this device, else the one
  // joined most recently, else Shared with me, else Welcome.
  let welcome = $state(false);
  let link = $state('');
  let linkError = $state('');
  let creating = $state(false);

  current.quick(true).then(() => {
    const home = current.home();
    if (home) router.go(home, { replace: true });
    else if (current.sharedCount > 0) router.go('/shared', { replace: true });
    else welcome = true;
  });

  function openLink(e: SubmitEvent) {
    e.preventDefault();
    const token = inviteToken(link);
    if (!token) {
      linkError = 'That doesn’t look like an invite link. It should contain /join/ followed by a long code.';
      return;
    }
    router.go(`/join/${token}`);
  }
</script>

{#if welcome}
  <section class="stack narrow">
    <PageHeader title="Welcome to Procedures" />
    <p>You’re not in a workspace yet.</p>

    <!-- Most people who get here are team members who signed in without their invite link. -->
    <form class="card stack" onsubmit={openLink}>
      <label>
        Have an invite link? Paste it here.
        <input type="text" inputmode="url" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="https://…/join/…" bind:value={link} oninput={() => (linkError = '')} />
      </label>
      {#if linkError}<p class="error small" role="alert">{linkError}</p>{/if}
      <div class="row"><button class="button primary" disabled={!link.trim()}>Open invite</button></div>
      <p class="muted small">No link? Ask whoever runs your team’s workspace to send you one, or to add your email to it.</p>
    </form>

    <div class="stack">
      <h2>Starting something new?</h2>
      <div class="row"><button class="button" onclick={() => (creating = true)}>Create a workspace for a team</button></div>
      <p class="small muted">Only if your team isn’t on Procedures yet. If it is, ask for an invite instead, so you don’t end up in an empty copy.</p>
      <details>
        <summary>Just for yourself?</summary>
        <p class="muted small">A personal workspace is private to you. Nobody else can join it.</p>
        <div class="row"><button class="button" onclick={createPersonalWorkspace}>Create a personal workspace</button></div>
      </details>
    </div>
  </section>

  <NameDialog
    bind:open={creating}
    title="New team workspace"
    label="Name"
    submitLabel="Create"
    maxlength={100}
    onsubmit={async (name) => {
      const { id } = await workspaces.create(name);
      await current.load(true);
      current.visit(id);
      router.go(`/w/${id}`);
    }}
  />
{:else}
  <p class="muted">Loading…</p>
{/if}
