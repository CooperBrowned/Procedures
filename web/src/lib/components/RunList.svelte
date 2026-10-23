<script lang="ts">
  import type { RunSummary } from '../run/api';
  import { runTitle } from '../run/title';
  import { navigate } from '../router.svelte';
  import { formatTime } from '../time';
  import ProgressBar from './ProgressBar.svelte';

  let { runs, showProcedure = false, empty = 'No runs yet.' }: { runs: RunSummary[]; showProcedure?: boolean; empty?: string } = $props();
</script>

{#if runs.length === 0}
  <p class="card empty muted">{empty}</p>
{:else}
  <ul class="items card">
    {#each runs as r (r.id)}
      <li>
        <a class="item run-item" href={`/r/${r.id}`} onclick={navigate}>
          <span class="grow stack-tight">
            <span>
              <span class="item-name">{runTitle(r, r.name)}</span>
              {#if r.state === 'completed'}<span class="tag tag-ok">Completed</span>{/if}
              {#if r.issue_count > 0}<span class="tag tag-warn">{r.issue_count} issue{r.issue_count === 1 ? '' : 's'}</span>{/if}
              {#if r.inactive}<span class="tag">Inactive</span>{/if}
            </span>
            <span class="muted small">
              {#if showProcedure}{r.procedure_title} · {/if}Rev {r.letter} · started {formatTime(r.created_ms)} by {r.creator_name}{#if r.deadline_ms}&nbsp;· due {formatTime(r.deadline_ms)}{/if}
            </span>
            <ProgressBar completed={r.progress_completed} skipped={r.progress_skipped} total={r.progress_total} compact />
          </span>
        </a>
      </li>
    {/each}
  </ul>
{/if}
