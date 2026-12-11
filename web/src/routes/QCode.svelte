<script lang="ts">
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { recordPath, resolveCode } from '../lib/inventory/api';
  import { navigate, router } from '../lib/router.svelte';

  // LBL-01: a scanned label's short link opens its record.
  let { code }: { code: string } = $props();
  let failed = $state(false);

  $effect(() => {
    const c = code;
    failed = false;
    resolveCode(c)
      .then((r) => router.go(recordPath(r), { replace: true }))
      .catch(() => (failed = true));
  });
</script>

<section class="stack">
  {#if failed}
    <PageHeader title="Label not found" />
    <p>This label isn’t in any of your workspaces. If it’s a colleague’s, ask them to add you to the workspace it belongs to.</p>
    <p><a href="/w" onclick={navigate}>Your workspaces</a></p>
  {:else}
    <p class="muted" role="status">Opening the label…</p>
  {/if}
</section>
