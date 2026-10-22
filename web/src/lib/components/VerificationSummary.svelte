<script lang="ts">
  import { rangeText, verificationTypeLabel, type VerificationDef } from '../editor/content';

  // How a verification reads in a locked revision or preview: what to record and its limits.
  let { v }: { v: VerificationDef } = $props();
  const icon = { checkbox: '☑', text: '✎', number: '#', image: '📷' } as const;
</script>

<li class="vsum">
  <span class="vsum-icon" aria-hidden="true">{icon[v.kind.type]}</span>
  <span class="grow">
    <span>{v.label || 'Untitled'}</span>
    <span class="muted small">
      · {verificationTypeLabel[v.kind.type]}{#if v.kind.type === 'number' && rangeText(v.kind)}&nbsp;· {rangeText(v.kind)}{/if}{#if v.kind.type === 'number' && v.kind.target}&nbsp;· target {v.kind.target}{/if}
    </span>
  </span>
  {#if v.optional}<span class="tag tag-muted">Optional</span>{/if}
</li>
