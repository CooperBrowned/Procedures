<script lang="ts">
  import { untrack } from 'svelte';
  import type { RevisionContent } from './content';
  import { MakeState } from './make.svelte';
  import MakePanel from './MakePanel.svelte';

  // MAKE-01..05 on a locked revision: what a run of it makes, installs, removes and uses, read-only.
  let { content, workspaceId }: { content: RevisionContent; workspaceId: string | null } = $props();

  const make = new MakeState(untrack(() => workspaceId));
  $effect(() => {
    make.spec = content.make ?? null;
    make.checks = content.steps.flatMap((n) => [n, ...n.children]).flatMap((n) => n.verifications.map((v) => v.input).filter((x): x is string => !!x));
  });
</script>

<MakePanel {make} editable={false} />
