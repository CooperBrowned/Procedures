<script lang="ts">
  import { sharing, type Kind } from '../api';
  import { navigate } from '../router.svelte';

  // SHR-04: shown for both private and missing items; never shows the title.
  let { kind, id }: { kind: Kind; id: string } = $props();

  let status = $state<'idle' | 'sending' | 'requested' | 'error'>('idle');
  let error = $state('');

  async function request() {
    status = 'sending';
    try {
      const res = await sharing.requestAccess(kind, id);
      if (res.status === 'has_access') location.reload();
      else status = 'requested';
    } catch (e) {
      status = 'error';
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<section class="card narrow stack">
  <h1>You need access</h1>
  <p>This {kind} doesn't exist, or it hasn't been shared with you. You can ask the owner for access.</p>
  {#if status === 'requested'}
    <p role="status">Request sent. The owner will see it next time they open Procedures.</p>
  {:else}
    <button class="button primary" disabled={status === 'sending'} onclick={request}>Request access</button>
  {/if}
  {#if status === 'error'}<p class="error" role="alert">{error}</p>{/if}
  <a href="/" onclick={navigate}>Go to My Procedures</a>
</section>
