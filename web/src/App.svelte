<script lang="ts">
  import { onMount, type Component } from 'svelte';
  import Logo from './lib/components/Logo.svelte';
  import Notices from './lib/components/Notices.svelte';
  import PendingDialog from './lib/components/PendingDialog.svelte';
  import UpdateBanner from './lib/components/UpdateBanner.svelte';
  import FeedbackHost from './lib/ui/FeedbackHost.svelte';
  import { connection } from './lib/connection.svelte';
  import { signInUrl } from './lib/api';
  import { deviceStorage } from './lib/offline/device.svelte';
  import { outbox } from './lib/offline/outbox.svelte';
  import { storage } from './lib/storage.svelte';
  import { matchPath, navigate, router } from './lib/router.svelte';
  import { session } from './lib/session.svelte';
  import Admin from './routes/Admin.svelte';
  import Folder from './routes/Folder.svelte';
  import Home from './routes/Home.svelte';
  import Join from './routes/Join.svelte';
  import Members from './routes/Members.svelte';
  import NotFound from './routes/NotFound.svelte';
  import Part from './routes/Part.svelte';
  import Parts from './routes/Parts.svelte';
  import Categories from './routes/Categories.svelte';
  import Locations from './routes/Locations.svelte';
  import LowStock from './routes/LowStock.svelte';
  import Stock from './routes/Stock.svelte';
  import StockItem from './routes/StockItem.svelte';
  import Procedure from './routes/Procedure.svelte';
  import Revision from './routes/Revision.svelte';
  import Run from './routes/Run.svelte';
  import Search from './routes/Search.svelte';
  import QCode from './routes/QCode.svelte';
  import Settings from './routes/Settings.svelte';
  import Shared from './routes/Shared.svelte';
  import Privacy from './routes/Privacy.svelte';
  import SignIn from './routes/SignIn.svelte';
  import Terms from './routes/Terms.svelte';
  import Workspace from './routes/Workspace.svelte';
  import Workspaces from './routes/Workspaces.svelte';

  let pendingOpen = $state(false);
  let started = false;

  let header: HTMLElement | undefined = $state();

  onMount(() => {
    session.refresh();
    // Sticky bars below the header need its real height (it grows with the iPhone notch inset).
    const ro = new ResizeObserver(() => document.documentElement.style.setProperty('--topbar-h', `${header?.offsetHeight ?? 61}px`));
    if (header) ro.observe(header);
    return () => ro.disconnect();
  });

  // "/" jumps to search from anywhere, as on most sites.
  function onKey(e: KeyboardEvent) {
    if (e.key !== '/' || e.ctrlKey || e.metaKey || e.altKey || !session.me) return;
    if ((e.target as HTMLElement).closest('input, textarea, select, [contenteditable], dialog')) return;
    e.preventDefault();
    if (router.path === '/search') document.querySelector<HTMLInputElement>('input[type=search]')?.focus();
    else router.go('/search');
  }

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
    ['/w', Workspaces],
    ['/w/:id', Workspace],
    ['/w/:id/members', Members],
    ['/w/:id/parts', Parts],
    ['/w/:id/parts/:partId', Part],
    ['/w/:id/categories', Categories],
    ['/w/:id/stock', Stock],
    ['/w/:id/stock/:itemId', StockItem],
    ['/w/:id/locations', Locations],
    ['/w/:id/low-stock', LowStock],
    ['/join/:token', Join],
    ['/search', Search],
    ['/q/:code', QCode],
    ['/f/:id', Folder],
    ['/p/:id', Procedure],
    ['/p/:id/rev/:letter', Revision],
    ['/r/:id', Run],
    ['/settings', Settings],
    ['/privacy', Privacy],
    ['/terms', Terms],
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

  // Pages anyone can read without signing in (Google's consent-screen review needs these public).
  const isPublicPage = $derived(router.path === '/privacy' || router.path === '/terms');

  const tab = (path: string) => (router.path === path ? 'page' : undefined);
</script>

<svelte:window onkeydown={onKey} />

<header class="topbar" bind:this={header}>
  <a href="/" class="brand" onclick={navigate}><Logo size={22} />Procedures</a>
  <div class="status">
    <span class="dot" class:offline={!connection.online} aria-hidden="true"></span>
    <!-- Only the connection state is announced; the unsynced count changes too often. -->
    <span class="status-text" role="status">{connection.online ? 'Online' : 'Offline'}</span>
    {#if connection.unsynced > 0}
      <button class="badge badge-button" onclick={() => (pendingOpen = true)} aria-haspopup="dialog" aria-label={`${connection.unsynced} change${connection.unsynced === 1 ? '' : 's'} waiting to sync`}>
        {connection.unsynced}<span class="hide-narrow">&nbsp;unsynced</span>
      </button>
    {/if}
  </div>
  {#if session.me}
    <a href="/search" class="icon-link" aria-label="Search (press /)" title="Search (/)" aria-current={router.path === '/search' ? 'page' : undefined} onclick={navigate}>
      <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" fill="none" stroke="currentColor" stroke-width="2" /><path d="M15.5 15.5 21 21" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>
    </a>
    <Notices />
  {/if}
  {#if session.me?.is_admin}
    <a href="/admin" class="nav-link hide-narrow" onclick={navigate}>Admin</a>
  {/if}
  {#if session.me}
    <a href="/settings" class="me" onclick={navigate} aria-label={`Settings for ${session.me.display_name}`} title="Settings">
      <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><circle cx="12" cy="8" r="4" fill="none" stroke="currentColor" stroke-width="2" /><path d="M4 21c1.5-4 4.5-6 8-6s6.5 2 8 6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>
      <span class="me-name hide-narrow">{session.me.display_name}</span>
    </a>
  {/if}
</header>

{#if session.me && !router.path.startsWith('/r/')}
  <!-- Hidden on the run page to keep the work in view on phones. -->
  <nav class="tabs" aria-label="Library">
    <div class="tabs-inner">
      <a href="/" aria-current={tab('/')} onclick={navigate}>Personal</a>
      <a href="/w" aria-current={router.path === '/w' || router.path.startsWith('/w/') ? 'page' : undefined} onclick={navigate}>Workspaces</a>
      <a href="/shared" aria-current={tab('/shared')} onclick={navigate}>Shared with me</a>
    </div>
  </nav>
{/if}

<UpdateBanner />

{#if session.me && deviceStorage.showInstallHint}
  <div class="banner row wrap" role="note">
    <span class="grow">To keep procedures and runs available offline on this iPhone or iPad, tap Share, then <strong>Add to Home Screen</strong>, and open Procedures from there.</span>
    <button class="button" onclick={() => deviceStorage.dismissInstallHint()}>Dismiss</button>
  </div>
{/if}

{#if outbox.needsSignIn && outbox.count > 0}
  <div class="banner banner-error row wrap" role="alert">
    <span class="grow">Your session expired. {outbox.count} change{outbox.count === 1 ? ' is' : 's are'} waiting on this device until you sign in again.</span>
    <a class="button primary" href={signInUrl(router.path)}>Sign in</a>
  </div>
{/if}

{#if session.me && storage.meter?.full}
  <div class="banner banner-error" role="alert">
    Photo storage is full, so new photos can’t be uploaded. Everything else works, and photos you take are kept on your device until there’s space.
  </div>
{:else if session.me && storage.meter?.warn}
  <div class="banner" role="note">Photo storage is {storage.percent.toFixed(0)}% full. Uploads stop at 98%.</div>
{/if}

<PendingDialog bind:open={pendingOpen} />

<main>
  {#if isPublicPage}
    <route.component {...route.params} />
  {:else if !session.loaded}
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
