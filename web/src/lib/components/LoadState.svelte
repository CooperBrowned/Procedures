<script lang="ts">
  // One way to show "still loading" and "couldn't load" on every page, with a way out.
  let { error = '', onretry }: { error?: string; onretry?: () => void } = $props();
</script>

{#if error}
  <section class="card stack" role="alert">
    <p>{error}</p>
    {#if onretry}<div class="row"><button class="button primary" onclick={onretry}>Try again</button></div>{/if}
  </section>
{:else}
  <p class="muted" role="status">Loading…</p>
{/if}
