<script lang="ts">
  import Dialog from '../components/Dialog.svelte';
  import { resolveCode } from '../inventory/api';
  import { codeFrom } from './code';
  import ScanView from './ScanView.svelte';

  // Scan a label to pick a record of one kind, in one workspace (a location for Add stock, a part
  // for the part chooser). Anything that isn't one of our labels goes to `ontext`, if given, so a
  // manufacturer barcode can be searched for.
  let {
    open = $bindable(false),
    workspaceId,
    kind,
    title = 'Scan a label',
    onpick,
    ontext,
  }: {
    open: boolean;
    workspaceId: string;
    kind: 'part' | 'item' | 'location';
    title?: string;
    onpick: (id: string) => void;
    ontext?: (text: string) => void;
  } = $props();
  let error = $state('');

  const NOUN = { part: 'part', item: 'stock item', location: 'location', run: 'run' } as const;

  async function scanned(text: string) {
    error = '';
    const code = codeFrom(text);
    if (!code) {
      if (ontext) {
        open = false;
        ontext(text);
      } else error = `That isn’t a ${NOUN[kind]} label.`;
      return;
    }
    try {
      const r = await resolveCode(code);
      if (r.workspace_id !== workspaceId) error = 'That label belongs to another workspace.';
      else if (r.kind === 'run') error = 'That label is for something a run hasn’t made yet.';
      else if (r.kind !== kind) error = `That’s a ${NOUN[r.kind]} label. Scan a ${NOUN[kind]} label.`;
      else {
        open = false;
        onpick(r.id);
      }
    } catch {
      error = 'That label isn’t in any of your workspaces.';
    }
  }
</script>

<Dialog bind:open {title}>
  {#if open}
    <div class="stack">
      <ScanView onscan={scanned} prompt={`Point the camera at a ${NOUN[kind]} label’s QR code.`} />
      {#if error}<p class="field-error" role="alert">{error}</p>{/if}
    </div>
  {/if}
</Dialog>
