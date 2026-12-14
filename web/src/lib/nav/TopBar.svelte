<script lang="ts">
  import { signOut } from '../account';
  import Logo from '../components/Logo.svelte';
  import Menu, { type MenuItem } from '../components/Menu.svelte';
  import Notices from '../components/Notices.svelte';
  import { connection } from '../connection.svelte';
  import { navigate, router } from '../router.svelte';
  import ScanDialog from '../scan/ScanDialog.svelte';
  import { session } from '../session.svelte';
  import { current, sameTabIn } from '../workspace/current.svelte';
  import Dialog from '../components/Dialog.svelte';
  import { deviceStorage } from '../offline/device.svelte';

  // docs/ui-flows/navigation.md §2: the top bar on every page.
  let { onpending, backTo }: { onpending: () => void; backTo: string | null } = $props();

  let header: HTMLElement | undefined = $state();
  let scanning = $state(false);

  $effect(() => {
    // Sticky bars below the header need its real height (it grows with the iPhone notch inset).
    const ro = new ResizeObserver(() => document.documentElement.style.setProperty('--topbar-h', `${header?.offsetHeight ?? 61}px`));
    if (header) ro.observe(header);
    return () => ro.disconnect();
  });

  const wsLabel = (w: { personal: boolean; name: string }) => (w.personal ? 'Personal' : w.name);
  const switcherLabel = $derived(current.outside ? 'Shared with me' : current.ws ? wsLabel(current.ws) : 'Workspaces');

  // §2: my workspaces, Shared with me (when something is), then All workspaces. It never offers
  // to make a personal workspace.
  const switcherItems = $derived.by((): MenuItem[] => {
    const items: MenuItem[] = current.live.map((w) => ({
      label: wsLabel(w),
      note: w.personal ? 'Only you' : undefined,
      current: !current.outside && w.id === current.id,
      onselect: () => router.go(sameTabIn(w.id, router.path)),
    }));
    if (current.sharedCount > 0) items.push({ label: 'Shared with me', current: current.outside, divider: true, onselect: () => router.go('/shared') });
    items.push({ label: 'All workspaces', divider: current.sharedCount === 0 && items.length > 0, onselect: () => router.go('/w') });
    return items;
  });

  // install-app-offline.md: the browser's own prompt where there is one, otherwise the steps.
  let installHelp = $state(false);
  async function install() {
    if (!(await deviceStorage.install())) installHelp = true;
  }

  const accountItems = $derived<MenuItem[]>([
    { label: 'Account settings', note: session.me ? session.me.email : undefined, noteBelow: true, onselect: () => router.go('/settings') },
    { label: 'Install the app', hidden: deviceStorage.standalone, onselect: install },
    { label: 'Admin', hidden: !session.me?.is_admin, onselect: () => router.go('/admin') },
    { label: 'Sign out', divider: true, onselect: signOut },
  ]);
</script>

<header class="topbar" class:has-back={!!backTo} bind:this={header}>
  {#if backTo}
    <button class="icon-link back-link" aria-label="Back" title="Back" onclick={() => router.back(backTo)}>
      <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="M15 5l-7 7 7 7" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round" /></svg>
    </button>
  {/if}
  <a href="/" class="brand" onclick={navigate} aria-label="Procedures, home"><Logo size={22} /><span class="brand-text">Procedures</span></a>
  {#if session.me}
    <Menu items={switcherItems} label={`Workspace: ${switcherLabel}. Switch workspace`} triggerClass="ws-switcher">
      {#snippet trigger()}<span class="ws-switcher-name">{switcherLabel}</span><span class="ws-switcher-caret" aria-hidden="true">▾</span>{/snippet}
    </Menu>
  {/if}
  <div class="status">
    <span class="dot" class:offline={!connection.online} aria-hidden="true"></span>
    <!-- Only the connection state is announced; the unsynced count changes too often. -->
    <span class="status-text" role="status">{connection.online ? 'Online' : 'Offline'}</span>
    {#if connection.unsynced > 0}
      <button class="badge badge-button" onclick={onpending} aria-haspopup="dialog" aria-label={`${connection.unsynced} change${connection.unsynced === 1 ? '' : 's'} waiting to sync`}>
        {connection.unsynced}<span class="hide-narrow">&nbsp;unsynced</span>
      </button>
    {/if}
  </div>
  {#if session.me}
    <a href="/search" class="icon-link" aria-label="Search (press /)" title="Search (/)" aria-current={router.path === '/search' ? 'page' : undefined} onclick={navigate}>
      <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" fill="none" stroke="currentColor" stroke-width="1.25" /><path d="M15.5 15.5 21 21" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" /></svg>
    </a>
    <!-- §2: on a phone, a label is the fastest way in from anywhere in the shop. -->
    <button class="icon-link scan-link" aria-label="Scan a label" title="Scan a label" onclick={() => (scanning = true)}>
      <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3M4 12h16" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" /></svg>
    </button>
    <Notices />
    <Menu items={accountItems} label={`Account: ${session.me.display_name}`} triggerClass="me">
      {#snippet trigger()}
        <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><circle cx="12" cy="8" r="4" fill="none" stroke="currentColor" stroke-width="1.25" /><path d="M4 21c1.5-4 4.5-6 8-6s6.5 2 8 6" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" /></svg>
        <!-- On a phone the connection dot rides on the account icon instead of taking its own room. -->
        <span class="me-dot dot" class:offline={!connection.online} aria-hidden="true"></span>
        <span class="me-name hide-narrow">{session.me?.display_name}</span>
      {/snippet}
    </Menu>
  {/if}
</header>

{#if session.me}<ScanDialog bind:open={scanning} />{/if}

<Dialog bind:open={installHelp} title="Install the app">
  {#if deviceStorage.ios}
    <ol class="stack-tight">
      <li>Tap the <strong>Share</strong> button (the square with an arrow) in Safari’s toolbar.</li>
      <li>Scroll down and tap <strong>Add to Home Screen</strong>.</li>
      <li>Tap <strong>Add</strong>, then open Procedures from your Home Screen.</li>
    </ol>
    <p class="small muted">Installed, procedures and runs you’ve opened stay available offline; Safari alone may clear them after a while.</p>
  {:else}
    <p>Use your browser’s menu: look for <strong>Install Procedures</strong>, <strong>Install app</strong> or <strong>Add to Home screen</strong>.</p>
    <p class="small muted">Chrome and Edge offer it from the address bar or the ⋮ menu; Firefox on a computer can’t install web apps.</p>
  {/if}
  <div class="row dialog-actions"><button class="button primary" onclick={() => (installHelp = false)}>OK</button></div>
</Dialog>
