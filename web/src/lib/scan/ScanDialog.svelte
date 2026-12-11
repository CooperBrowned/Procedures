<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import { recordPath, resolveCode } from '../inventory/api';
  import { router } from '../router.svelte';
  import { codeFrom } from './code';
  import ScanMove from './ScanMove.svelte';
  import ScanView from './ScanView.svelte';

  // LBL-04: scan a label to open its record; anything else is searched for.
  let { open = $bindable(false) }: { open: boolean } = $props();
  let error = $state('');
  let moving = $state(false);

  async function scanned(text: string) {
    error = '';
    const code = codeFrom(text);
    if (!code) {
      open = false;
      router.go(`/search?q=${encodeURIComponent(text)}`);
      return;
    }
    try {
      const r = await resolveCode(code);
      open = false;
      router.go(recordPath(r));
    } catch {
      error = 'That label isn’t in any of your workspaces.';
    }
  }
</script>

<Dialog bind:open title="Scan">
  {#if open}
    <div class="stack">
      <ScanView onscan={scanned} />
      {#if error}<p class="field-error" role="alert">{error}</p>{/if}
      <button class="button" onclick={() => ((open = false), (moving = true))}>Scan to move stock…</button>
    </div>
  {/if}
</Dialog>
<ScanMove bind:open={moving} />
