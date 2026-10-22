<script lang="ts">
  import { appUpdate } from '../pwa.svelte';

  let reloading = $state(false);
</script>

{#if appUpdate.available}
  <div class="update-banner" role="status">
    <span>A new version of Procedures is available.</span>
    <button
      class="button primary"
      disabled={reloading}
      onclick={() => {
        reloading = true;
        appUpdate.reload();
      }}>Reload</button
    >
  </div>
{/if}
