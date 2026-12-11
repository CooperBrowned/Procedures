<script lang="ts">
  import { checkName, specText, verificationTypeLabel, type VerificationDef } from '../editor/content';

  // How a verification reads in a locked revision or preview: what to record and its limits.
  let { v }: { v: VerificationDef } = $props();
  const icon = { checkbox: '☑', text: '✎', number: '#', image: '📷', part: '⚙' } as const;
</script>

<li class="vsum">
  <span class="vsum-icon" aria-hidden="true">{icon[v.kind.type]}</span>
  <span class="grow">
    <span>{checkName(v)}</span>
    <span class="muted small">
      · {verificationTypeLabel[v.kind.type]}{#if specText(v.kind)}&nbsp;· {specText(v.kind)}{/if}
    </span>
  </span>
  {#if v.optional}<span class="tag tag-muted">Optional</span>{/if}
</li>
