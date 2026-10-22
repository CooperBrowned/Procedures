<script lang="ts">
  import { onMount } from 'svelte';
  import { connection } from './lib/connection.svelte';
  import { matchPath, navigate, router } from './lib/router.svelte';
  import { session } from './lib/session.svelte';
  import Admin from './routes/Admin.svelte';
  import Home from './routes/Home.svelte';
  import NotFound from './routes/NotFound.svelte';
  import Settings from './routes/Settings.svelte';
  import SignIn from './routes/SignIn.svelte';

  onMount(() => {
    session.refresh();
  });

  const Page = $derived.by(() => {
    if (matchPath('/', router.path)) return Home;
    if (matchPath('/settings', router.path)) return Settings;
    if (matchPath('/admin', router.path)) return Admin;
    return NotFound;
  });
</script>

<header class="topbar">
  <a href="/" class="brand" onclick={navigate}>Procedures</a>
  <div class="status" role="status" aria-live="polite">
    <span class="dot" class:offline={!connection.online} aria-hidden="true"></span>
    <span>{connection.online ? 'Online' : 'Offline'}</span>
    {#if connection.unsynced > 0}
      <span class="badge">{connection.unsynced} unsynced</span>
    {/if}
  </div>
  {#if session.me?.is_admin}
    <a href="/admin" class="nav-link" onclick={navigate}>Admin</a>
  {/if}
  {#if session.me}
    <a href="/settings" class="me" onclick={navigate}>{session.me.display_name}</a>
  {/if}
</header>

<main>
  {#if !session.loaded}
    <p class="muted">Loading…</p>
  {:else if !session.me}
    <SignIn />
  {:else}
    <Page />
  {/if}
</main>
