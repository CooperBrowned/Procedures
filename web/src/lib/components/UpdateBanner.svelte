<script lang="ts">
  import { appUpdate } from '../pwa.svelte';

  import { router } from '../router.svelte';

  let reloading = $state(false);
  // "Later" hides it until the next page.
  let laterOn = $state<string | null>(null);
</script>

{#if appUpdate.available && laterOn !== router.path}
  <div class="update-banner" role="status">
    <span class="grow">A new version of Procedures is available. Reloading keeps your work: changes are saved as you go.</span>
    <button class="button" onclick={() => (laterOn = router.path)}>Later</button>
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
