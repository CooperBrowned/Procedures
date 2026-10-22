<script lang="ts">
  import { admin, type QuotaMetric } from '../api';

  // PLAT-05: usage against the Workers Free limits.
  let data = $state<{ date: string; configured: boolean; metrics: QuotaMetric[] } | null>(null);
  let error = $state('');
  let loading = $state(false);

  async function load() {
    loading = true;
    try {
      data = await admin.quota();
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }
  load();

  const nf = new Intl.NumberFormat();
  function size(bytes: number): string {
    const units = ['B', 'KB', 'MB', 'GB'];
    let n = bytes;
    let i = 0;
    while (n >= 1024 && i < units.length - 1) (n /= 1024), i++;
    return `${n.toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
  }
  const show = (m: QuotaMetric, v: number) => (m.unit === 'bytes' ? size(v) : nf.format(v));
  const pct = (m: QuotaMetric) => (m.used === null ? 0 : Math.min(100, (m.used / m.limit) * 100));
</script>

<section class="card stack" aria-labelledby="quota-h">
  <div class="row wrap">
    <h2 id="quota-h" class="grow">Free-plan usage</h2>
    <button class="button" disabled={loading} onclick={load}>{loading ? 'Refreshing…' : 'Refresh'}</button>
  </div>
  {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  {#if data}
    <p class="muted small">Daily numbers reset at 00:00 UTC (today is {data.date} UTC).</p>
    <ul class="list quota-list">
      {#each data.metrics as m (m.key)}
        <li class="stack-tight">
          <div class="row wrap small">
            <span class="grow">{m.label}</span>
            {#if m.used !== null}
              <span>{show(m, m.used)} of {show(m, m.limit)} · {pct(m).toFixed(pct(m) < 10 ? 1 : 0)}%</span>
            {:else}
              <span class="muted">{data.configured ? 'Not available' : 'Not connected'}</span>
            {/if}
          </div>
          <div class="quota-bar" role="meter" aria-label={m.label} aria-valuemin="0" aria-valuemax={m.limit} aria-valuenow={m.used ?? 0} aria-valuetext={m.used === null ? 'unknown' : `${pct(m).toFixed(0)} percent`}>
            <span class:warn={pct(m) >= 80} class:full={pct(m) >= 95} style={`width:${pct(m)}%`}></span>
          </div>
          {#if m.error}<p class="muted small">Cloudflare said: {m.error}</p>{/if}
        </li>
      {/each}
    </ul>
    {#if !data.configured}
      <p class="muted small">
        Request and database numbers come from Cloudflare’s analytics. To show them, set the <code>CF_ACCOUNT_ID</code> variable and a
        <code>CF_API_TOKEN</code> secret with Account Analytics: Read (see docs/deploy.md). Image storage is always counted here.
      </p>
    {/if}
  {:else if !error}
    <p class="muted">Loading…</p>
  {/if}
</section>
