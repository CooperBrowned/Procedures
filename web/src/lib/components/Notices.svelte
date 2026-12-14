<script lang="ts">
  import { onMount } from 'svelte';
  import { sharing, type Notice } from '../api';
  import { navigate } from '../router.svelte';
  import Dialog from './Dialog.svelte';

  // SHR-04 [ASSUMED]: access requests appear as in-app notices for the owner.
  let notices = $state<Notice[]>([]);
  let open = $state(false);
  let error = $state('');

  async function load() {
    try {
      notices = await sharing.notices();
    } catch {
      // offline or signed out; the badge just stays as it was
    }
  }

  // Checked once a minute while the app is on screen, and as soon as it comes back.
  onMount(() => {
    load();
    const timer = setInterval(() => document.visibilityState === 'visible' && load(), 60_000);
    const back = () => document.visibilityState === 'visible' && load();
    document.addEventListener('visibilitychange', back);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', back);
    };
  });

  async function resolve(n: Notice, action: 'grant_viewer' | 'grant_editor' | 'dismiss') {
    error = '';
    try {
      await sharing.resolve(n.id, action);
      notices = notices.filter((x) => x.id !== n.id);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

{#if notices.length > 0}
  <button class="button notices" onclick={() => (open = true)} aria-label={`${notices.length} access request${notices.length === 1 ? '' : 's'}`}>
    🔔 <span class="badge">{notices.length}</span>
  </button>
{/if}

<Dialog bind:open title="Access requests">
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <ul class="list">
    {#each notices as n (n.id)}
      <li class="stack">
        <div>
          <strong>{n.requester_name}</strong> <span class="muted small">({n.requester_email})</span> asked for access to
          <a href={`/${n.resource_type === 'folder' ? 'f' : 'p'}/${n.resource_id}`} onclick={(e) => { open = false; navigate(e); }}>{n.title}</a>
        </div>
        <div class="row wrap">
          <button class="button primary" onclick={() => resolve(n, 'grant_viewer')}>Allow viewing</button>
          <button class="button" onclick={() => resolve(n, 'grant_editor')}>Allow editing</button>
          <button class="button" onclick={() => resolve(n, 'dismiss')}>Dismiss</button>
        </div>
      </li>
    {:else}
      <li class="muted">No pending requests.</li>
    {/each}
  </ul>
</Dialog>
