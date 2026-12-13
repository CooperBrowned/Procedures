<script lang="ts">
  import { onMount, type Component } from 'svelte';
  import PendingDialog from './lib/components/PendingDialog.svelte';
  import UpdateBanner from './lib/components/UpdateBanner.svelte';
  import FeedbackHost from './lib/ui/FeedbackHost.svelte';
  import { signInUrl } from './lib/api';
  import { deviceStorage } from './lib/offline/device.svelte';
  import { outbox } from './lib/offline/outbox.svelte';
  import { storage } from './lib/storage.svelte';
  import { matchPath, router } from './lib/router.svelte';
  import { session } from './lib/session.svelte';
  import Admin from './routes/Admin.svelte';
  import Folder from './routes/Folder.svelte';
  import Landing from './routes/Landing.svelte';
  import TopBar from './lib/nav/TopBar.svelte';
  import WorkspaceTabs from './lib/nav/WorkspaceTabs.svelte';
  import { current, workspaceOfPath } from './lib/workspace/current.svelte';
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
  import StockPart from './routes/StockPart.svelte';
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
  import WorkspaceHome from './routes/WorkspaceHome.svelte';
  import WorkspaceProcedures from './routes/WorkspaceProcedures.svelte';
  import WorkspaceRuns from './routes/WorkspaceRuns.svelte';
  import WorkspaceSettings from './routes/WorkspaceSettings.svelte';
  import Workspaces from './routes/Workspaces.svelte';

  let pendingOpen = $state(false);
  let started = false;

  onMount(() => {
    session.refresh();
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
      current.load();
    }
  });

  // docs/ui-flows/navigation.md §1: a workspace page makes its workspace current (if I'm in it);
  // Shared with me puts me outside every workspace. Item pages do it through their breadcrumb.
  $effect(() => {
    const id = workspaceOfPath(router.path);
    if (id && current.list?.some((w) => w.id === id && !w.archived)) current.visit(id);
    else if (router.path === '/shared') current.outside = true;
  });

  // §3: the tabs are hidden where the screen belongs to the work (runs, the editor, previews) and
  // on the pages that are about every workspace.
  const tabsHidden = $derived(
    router.path === '/' || router.path === '/w' || router.path === '/shared' || router.path.startsWith('/join/') || router.path.startsWith('/r/') || /^\/p\/[^/]+\/rev\//.test(router.path),
  );
  const tabsWs = $derived(session.me && !tabsHidden && !current.outside ? current.ws : null);
  $effect(() => {
    document.body.classList.toggle('has-bottom-tabs', !!tabsWs);
  });

  // §2: pages without tabs that you came into get a way back.
  const backTo = $derived.by(() => {
    if (router.path.startsWith('/r/')) return current.ws ? `/w/${current.ws.id}/procedures` : '/';
    const rev = /^\/p\/([^/]+)\/rev\//.exec(router.path);
    return rev ? `/p/${rev[1]}` : null;
  });

  // SHR-04: stable, shareable URLs.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const routes: [string, Component<any>][] = [
    ['/', Landing],
    ['/shared', Shared],
    ['/w', Workspaces],
    ['/w/:id', WorkspaceHome],
    ['/w/:id/procedures', WorkspaceProcedures],
    ['/w/:id/runs', WorkspaceRuns],
    ['/w/:id/settings', WorkspaceSettings],
    ['/w/:id/members', Members],
    ['/w/:id/parts', Parts],
    ['/w/:id/parts/:partId', Part],
    ['/w/:id/categories', Categories],
    ['/w/:id/stock', Stock],
    ['/w/:id/stock/:itemId', StockItem],
    ['/w/:id/stock/part/:partId', StockPart],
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

</script>

<svelte:window onkeydown={onKey} />

<TopBar onpending={() => (pendingOpen = true)} {backTo} />

{#if tabsWs}
  <WorkspaceTabs ws={tabsWs} />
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
