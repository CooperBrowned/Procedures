<script lang="ts">
  // RUN-22: completed, skipped and remaining as distinct segments, with "x / y".
  let { completed, skipped, total, compact = false }: { completed: number; skipped: number; total: number; compact?: boolean } = $props();
  const pct = (n: number) => (total ? (n / total) * 100 : 0);
  const resolved = $derived(completed + skipped);
</script>

<div class="progress" class:compact role="img" aria-label={`${resolved} of ${total} steps resolved: ${completed} completed, ${skipped} skipped`}>
  <div class="progress-track">
    <span class="seg-completed" style={`width:${pct(completed)}%`}></span>
    <span class="seg-skipped" style={`width:${pct(skipped)}%`}></span>
  </div>
  <span class="progress-label">{resolved} / {total}</span>
</div>
