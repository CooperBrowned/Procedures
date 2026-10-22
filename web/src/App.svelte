<script lang="ts">
  import { onMount, type Component } from 'svelte';
  import Notices from './lib/components/Notices.svelte';
  import PendingDialog from './lib/components/PendingDialog.svelte';
  import UpdateBanner from './lib/components/UpdateBanner.svelte';
  import FeedbackHost from './lib/ui/FeedbackHost.svelte';
  import { connection } from './lib/connection.svelte';
  import { deviceStorage } from './lib/offline/device.svelte';
  import { matchPath, navigate, router } from './lib/router.svelte';
  import { session } from './lib/session.svelte';
  import Admin from './routes/Admin.svelte';
  import Folder from './routes/Folder.svelte';
  import Home from './routes/Home.svelte';
  import NotFound from './routes/NotFound.svelte';
  import Procedure from './routes/Procedure.svelte';
  import Revision from './routes/Revision.svelte';
  import Run from './routes/Run.svelte';
  import Search from './routes/Search.svelte';
  import Settings from './routes/Settings.svelte';
  import Shared from './routes/Shared.svelte';
  import SignIn from './routes/SignIn.svelte';

  let pendingOpen = $state(false);
  let started = false;

  onMount(() => {
    session.refresh();
  });

  // M7: once someone is signed in, keep their offline copies fresh and sync what's waiting.
  $effect(() => {
    if (session.me && !started) {
      started = true;
      deviceStorage.start();
    }
  });

  // SHR-04: stable, shareable URLs.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const routes: [string, Component<any>][] = [
    ['/', Home],
    ['/shared', Shared],
    ['/search', Search],
    ['/f/:id', Folder],
    ['/p/:id', Procedure],
    ['/p/:id/rev/:letter', Revision],
    ['/r/:id', Run],
    ['/settings', Settings],
    ['/admin', Admin],
  ];

  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const route: { component: Component<any>; params: Record<string, string> } = $derived.by(() => {
    for (const [pattern, component] of routes) {
      const params = matchPath(pattern, router.path);
      if (params) return { component, params };
    }
    return { component: NotFound, params: {} };
  });

  const tab = (path: string) => (router.path === path ? 'page' : undefined);
</script>

<header class="topbar">
  <a href="/" class="brand" onclick={navigate}>Procedures</a>
  <div class="status" role="status" aria-live="polite">
    <span class="dot" class:offline={!connection.online} aria-hidden="true"></span>
    <span>{connection.online ? 'Online' : 'Offline'}</span>
    {#if connection.unsynced > 0}
      <button class="badge badge-button" onclick={() => (pendingOpen = true)} aria-haspopup="dialog">{connection.unsynced} unsynced</button>
    {/if}
  </div>
  {#if session.me}
    <Notices />
  {/if}
  {#if session.me?.is_admin}
    <a href="/admin" class="nav-link" onclick={navigate}>Admin</a>
  {/if}
  {#if session.me}
    <a href="/settings" class="me" onclick={navigate}>{session.me.display_name}</a>
  {/if}
</header>

{#if session.me}
  <nav class="tabs" aria-label="Library">
    <a href="/" aria-current={tab('/')} onclick={navigate}>My Procedures</a>
    <a href="/shared" aria-current={tab('/shared')} onclick={navigate}>Shared with me</a>
  </nav>
{/if}

<UpdateBanner />

{#if session.me && deviceStorage.showInstallHint}
  <div class="banner row wrap" role="note">
    <span class="grow">To keep procedures and runs available offline on this iPhone or iPad, tap Share, then <strong>Add to Home Screen</strong>, and open Procedures from there.</span>
    <button class="button" onclick={() => deviceStorage.dismissInstallHint()}>Dismiss</button>
  </div>
{/if}

<PendingDialog bind:open={pendingOpen} />

<main>
  {#if !session.loaded}
    <p class="muted">Loading…</p>
  {:else if !session.me}
    <SignIn />
  {:else}
    {#key router.path}
      <route.component {...route.params} />
    {/key}
  {/if}
</main>

<FeedbackHost />
