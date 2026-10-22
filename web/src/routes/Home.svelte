<script lang="ts">
  import { session } from '../lib/session.svelte';
</script>

<section class="stack">
  <h1>My Procedures</h1>
  <p class="muted">
    Signed in as {session.me?.email}{#if session.me?.org_name}&nbsp;· {session.me.org_name}{/if}
  </p>
  <div class="card empty">
    <p>No procedures yet.</p>
    <p class="muted">Creating procedures arrives in milestone M3.</p>
  </div>
</section>
