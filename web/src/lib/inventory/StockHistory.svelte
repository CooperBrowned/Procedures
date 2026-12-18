<script lang="ts">
  import type { Member } from '../api';
  import { navigate } from '../router.svelte';
  import { formatTime } from '../time';
  import { inventory, OP_LABEL, STATUS_LABEL, type HistView } from './api';
  import { sizeShort } from './raw';

  // STK-12: stock history for an item, a part or a location, filterable by operation and
  // person, and exportable as CSV (TRC-04).
  let {
    workspaceId,
    rows,
    members = [],
    showItem = true,
    filename = 'stock-history.csv',
  }: { workspaceId: string; rows: HistView[]; members?: Member[]; showItem?: boolean; filename?: string } = $props();

  // STK-11: the workspace's ledger is hash-chained; say whether it checks out.
  let verified = $state<{ ok: boolean; broken_at?: number } | null>(null);
  $effect(() => {
    inventory(workspaceId)
      .verify()
      .then((v) => (verified = v))
      .catch(() => {});
  });

  let op = $state('');
  let who = $state('');
  // RAW-17: changes the app made itself (a one-time conversion) are by "app".
  const names = $derived(new Map([...members.filter((m) => m.user_id).map((m) => [m.user_id!, m.name || m.email] as [string, string]), ['app', 'The app'] as [string, string]]));
  const ops = $derived([...new Set(rows.flatMap((r) => r.row.ops.split(',')))]);
  const people = $derived([...new Set(rows.map((r) => r.row.actor))]);
  const shown = $derived(rows.filter((r) => (!op || r.row.ops.split(',').includes(op)) && (!who || r.row.actor === who)));
  const opText = (ops: string) => ops.split(',').map((o) => OP_LABEL[o] ?? o).join(', ');

  function csv() {
    const esc = (v: string) => (/[",\r\n]/.test(v) || /^[=+\-@\t\r]/.test(v) ? `"${(/^[=+\-@\t\r]/.test(v) && isNaN(Number(v)) ? `'${v}` : v).replace(/"/g, '""')}"` : v);
    const lines = [['When', 'Who', 'What', 'Part', 'Serial/lot', 'Before', 'After', 'Status', 'From', 'To', 'Note'].join(',')];
    for (const r of shown) {
      lines.push(
        [new Date(r.row.ms).toISOString(), names.get(r.row.actor) ?? r.row.actor, opText(r.row.ops), r.part, r.serial ?? '', r.row.before_q ?? '', r.row.after_q ?? '', r.row.status, r.from ?? '', r.to ?? '', r.row.note ?? '']
          .map((v) => esc(String(v)))
          .join(','),
      );
    }
    const url = URL.createObjectURL(new Blob([lines.join('\r\n')], { type: 'text/csv' }));
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    a.click();
    URL.revokeObjectURL(url);
  }
</script>

<div class="stack-tight">
  {#if verified?.ok}
    <p class="small muted">✓ History verified: every recorded change is intact and in order.</p>
  {:else if verified}
    <p class="notice small" role="alert">The history failed its integrity check at entry {verified.broken_at}. Tell a workspace admin: a record may have been altered outside the app.</p>
  {/if}
  <div class="row wrap">
    <select aria-label="Filter by operation" bind:value={op}>
      <option value="">Every operation</option>
      {#each ops as o (o)}<option value={o}>{OP_LABEL[o] ?? o}</option>{/each}
    </select>
    {#if people.length > 1}
      <select aria-label="Filter by person" bind:value={who}>
        <option value="">Everyone</option>
        {#each people as p (p)}<option value={p}>{names.get(p) ?? 'Someone'}</option>{/each}
      </select>
    {/if}
    <span class="grow"></span>
    {#if shown.length}<button class="button small" onclick={csv}>Export CSV</button>{/if}
  </div>
  {#if !shown.length}
    <p class="muted small">No history{op || who ? ' matches' : ' yet'}.</p>
  {:else}
    <ol class="list card history stock-history">
      {#each shown as r (`${r.row.seq}-${r.row.item_id}`)}
        <li class="stack-tight">
          <div class="row wrap">
            <strong>{opText(r.row.ops)}</strong>
            {#if showItem}<a href={`/w/${workspaceId}/stock/${r.row.item_id}`} onclick={navigate}>{r.part}{r.serial ? ` ${r.serial}` : ''}</a>{/if}
            <span class="grow"></span>
            <span class="small muted">{names.get(r.row.actor) ?? 'Someone'} · {formatTime(r.row.ms)}</span>
          </div>
          <span class="small">
            {#if r.row.before_q !== null && r.row.before_q !== r.row.after_q}{r.row.before_q} → {r.row.after_q}{:else if r.row.before_q === null}{r.row.after_q}{/if}
            {#if r.from !== r.to}{r.from ?? ''}{r.from && r.to ? ' → ' : ''}{r.to ?? ''}{:else if r.to}{r.row.before_q !== null && r.row.before_q === r.row.after_q ? '' : ' · '}{r.to}{/if}
            {#if r.row.status !== 'ok'}{' · '}{STATUS_LABEL[r.row.status]}{/if}
            {#if r.row.note}{' · '}<em>{r.row.note}</em>{/if}
          </span>
          {#if r.row.size_b || r.row.size_a}
            <!-- RAW-05: what the cut did to the piece. -->
            <span class="small piece-size" data-testid="hist-size">{r.row.size_b ? sizeShort(JSON.parse(r.row.size_b)) : ''}{r.row.size_b && r.row.size_a ? ' → ' : ''}{r.row.size_a ? sizeShort(JSON.parse(r.row.size_a)) : r.row.size_b ? 'used up' : ''}</span>
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
</div>
