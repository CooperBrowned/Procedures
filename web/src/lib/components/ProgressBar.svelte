<script lang="ts">
  // RUN-22: completed, skipped and remaining as distinct segments, with "x / y".
  // SCHED-01: a goal's tasks use it too (`what`).
  let { completed, skipped, total, compact = false, what = 'steps' }: { completed: number; skipped: number; total: number; compact?: boolean; what?: string } = $props();
  const pct = (n: number) => (total ? (n / total) * 100 : 0);
  const resolved = $derived(completed + skipped);
</script>

<div class="progress" class:compact role="img" aria-label={what === 'steps' ? `${resolved} of ${total} steps resolved: ${completed} completed, ${skipped} skipped` : `${completed} of ${total} ${what} done`}>
  <div class="progress-track">
    <span class="seg-completed" style={`width:${pct(completed)}%`}></span>
    <span class="seg-skipped" style={`width:${pct(skipped)}%`}></span>
  </div>
  <span class="progress-label">{resolved} / {total}</span>
</div>
