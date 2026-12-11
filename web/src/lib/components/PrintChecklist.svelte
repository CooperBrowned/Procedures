<script lang="ts">
  import { checkName, specText, type NodeDef, type RevisionContent, type VerificationDef } from '../editor/content';
  import { renderMarkdown } from '../markdown';

  // A revision as a paper checklist (see lib/print.ts): every step and substep with a Done box and
  // initials, its instructions, and a row per verification to tick or write in. Laid out for A4 and
  // US Letter by the print styles in app.css (.print-sheet).
  let {
    title,
    description,
    letter,
    content,
    lockedMs,
    hash,
  }: {
    title: string;
    description: string;
    letter: string;
    content: RevisionContent;
    /** Null for a draft. */
    lockedMs: number | null;
    hash: string | null;
  } = $props();

  const date = (ms: number) => new Date(ms).toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;
  const subCount = $derived(content.steps.reduce((n, s) => n + s.children.length, 0));
  const counts = $derived(plural(content.steps.length, 'step') + (subCount ? `, ${plural(subCount, 'substep')}` : ''));
  const unit = (v: VerificationDef) => (v.kind.type === 'number' ? (v.kind.unit ?? '') : '');
  const limits = (v: VerificationDef) => (v.kind.type === 'number' && (v.kind.min || v.kind.max || v.kind.target) ? specText(v.kind) : '');
</script>

{#snippet field(label: string)}
  <div class="ps-field">
    <span class="ps-field-label">{label}</span>
    <span class="ps-write"></span>
  </div>
{/snippet}

{#snippet node(n: NodeDef, number: string, sub: boolean)}
  <section class="ps-node" class:ps-sub={sub}>
    <div class="ps-node-head">
      <span class="ps-num">{number}</span>
      <h2 class="ps-node-title">{n.title || 'Untitled'}</h2>
      <span class="ps-done"><span class="ps-box" aria-hidden="true"></span>Done</span>
      <span class="ps-initials">Initials<span class="ps-write"></span></span>
    </div>
    {#if n.instructions.trim()}
      <!-- Sanitized by DOMPurify in renderMarkdown, as everywhere else (EDIT-06). -->
      <div class="ps-instructions markdown">{@html renderMarkdown(n.instructions)}</div>
    {/if}
    {#if sub === false && n.children.length}
      <p class="ps-note">
        Complete {n.children.length === 1 ? `substep ${number}.1` : `substeps ${number}.1–${number}.${n.children.length}`} below, then tick Done for this step.
      </p>
    {/if}
    {#if n.verifications.length}
      <table class="ps-checks">
        <tbody>
          {#each n.verifications as v (v.id)}
            <tr>
              <td class="ps-check-mark">
                {#if v.kind.type === 'checkbox' || v.kind.type === 'image'}<span class="ps-box" aria-hidden="true"></span>{/if}
              </td>
              <td class="ps-check-what">
                {#if v.kind.type === 'image'}<strong>Take a picture</strong>{#if v.label}: {v.label}{/if}
                {:else}{checkName(v)}{/if}
                {#if v.optional}<span class="ps-optional">optional</span>{/if}
                {#if limits(v)}<div class="ps-limits">{limits(v)}</div>{/if}
              </td>
              <td class="ps-check-entry">
                {#if v.kind.type === 'number'}
                  <span class="ps-value"></span>{#if unit(v)}<span class="ps-unit">{unit(v)}</span>{/if}
                {:else if v.kind.type === 'text'}
                  <span class="ps-lines"><span></span><span></span></span>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>
{/snippet}

<article class="print-sheet">
  <header class="ps-head">
    <div class="ps-title-row">
      <h1>{title}</h1>
      <span class="ps-rev">Rev {letter}</span>
    </div>
    <p class="ps-meta">
      {#if lockedMs}Locked {date(lockedMs)}{#if hash} · Fingerprint {hash.slice(7, 19)}{/if}{:else}<strong>DRAFT</strong>: not locked, so steps may still change{/if}
      · {counts} · Printed {date(Date.now())}
    </p>
    {#if description.trim()}<p class="ps-desc">{description}</p>{/if}
    <div class="ps-fields">
      {@render field('Run / name')}
      {@render field('Date')}
      {@render field('Performed by')}
    </div>
    <p class="ps-legend">
      <span class="ps-box" aria-hidden="true"></span> Tick each box when done. Write values in the boxes, and note anything out of range or skipped (with
      the reason) beside the step.
    </p>
  </header>

  {#each content.steps as step, si (step.id)}
    {@render node(step, `${si + 1}`, false)}
    {#each step.children as c, ci (c.id)}
      {@render node(c, `${si + 1}.${ci + 1}`, true)}
    {/each}
  {:else}
    <p>This revision has no steps.</p>
  {/each}

  <footer class="ps-signoff">
    <h2>Sign-off</h2>
    <div class="ps-fields">
      {@render field('Completed by')}
      {@render field('Signature')}
      {@render field('Date')}
    </div>
  </footer>
</article>
