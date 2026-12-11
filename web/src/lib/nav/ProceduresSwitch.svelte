<script lang="ts">
  import { navigate } from '../router.svelte';

  // The Procedures tab has two views: the library, and every run in the workspace (navigation.md §3).
  let { workspaceId, current }: { workspaceId: string; current: 'procedures' | 'runs' } = $props();
</script>

<nav class="view-switch" aria-label="Procedures or runs">
  <a href={`/w/${workspaceId}/procedures`} onclick={navigate} aria-current={current === 'procedures' ? 'page' : undefined}>Procedures</a>
  <a href={`/w/${workspaceId}/runs`} onclick={navigate} aria-current={current === 'runs' ? 'page' : undefined}>Runs</a>
</nav>
