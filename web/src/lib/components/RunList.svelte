<script lang="ts">
  import type { RunSummary } from '../run/api';
  import { runTitle } from '../run/title';
  import { runNumber } from '../numbers';
  import { navigate } from '../router.svelte';
  import { formatTime } from '../time';
  import Icon from './Icon.svelte';
  import ProgressBar from './ProgressBar.svelte';

  let {
    runs,
    showProcedure = false,
    empty = 'No runs yet.',
    assignees,
  }: { runs: RunSummary[]; showProcedure?: boolean; empty?: string; assignees?: Record<string, string[]> } = $props();
  const now = Date.now();
</script>

{#if runs.length === 0}
  <p class="card empty muted">{empty}</p>
{:else}
  <ul class="items card">
    {#each runs as r (r.id)}
      <li>
        <a class="item run-item" href={`/r/${r.id}`} onclick={navigate}>
          <span class="item-icon run-icon" class:done={r.state === 'completed'}><Icon name="run" size={18} /></span>
          <span class="item-text">
            <span class="item-title-line">
              <span class="item-name">{runTitle(r, r.name)}</span>
              {#if r.state === 'completed'}<span class="tag tag-ok">Completed</span>{/if}
              {#if r.issue_count > 0}<span class="tag tag-warn">{r.issue_count} issue{r.issue_count === 1 ? '' : 's'}</span>{/if}
              {#if r.inactive}<span class="tag">Inactive</span>{/if}
            </span>
            <span class="item-meta">
              {#if runNumber(r)}<span class="mono" data-testid="run-number">{runNumber(r)}</span>{' · '}{/if}{#if showProcedure}{r.procedure_title}{' · '}{/if}Started {formatTime(r.created_ms)} by {r.creator_name}{#if assignees?.[r.id]?.length}&nbsp;· for {assignees[r.id]!.join(', ')}{/if}{#if r.deadline_ms}&nbsp;· <span class:overdue={r.state === 'open' && r.deadline_ms < now}>due {formatTime(r.deadline_ms)}</span>{/if}
            </span>
          </span>
          <span class="run-progress"><ProgressBar completed={r.progress_completed} skipped={r.progress_skipped} total={r.progress_total} compact /></span>
          <span class="chevron"><Icon name="chevron" size={18} /></span>
        </a>
      </li>
    {/each}
  </ul>
{/if}
