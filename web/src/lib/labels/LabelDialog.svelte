<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { inventory } from '../inventory/api';
  import { download, fileName } from './download';
  import { pages, qrOnlyPage, SIZES, sizeOf, toSvg, toText, type LabelData, type LabelRecord, type SizeId } from './layout';
  import { labelMesh, to3mf, toStl } from './mesh';
  import { toPdf } from './pdf';
  import { toPng } from './png';

  // LBL-01..03: print or save labels for parts, stock items and locations. Everything is made
  // in the browser; the server only hands out each record's short link.
  let { open = $bindable(false), workspaceId, records, title = 'Labels' }: { open: boolean; workspaceId: string; records: LabelRecord[]; title?: string } = $props();

  let labels = $state<LabelData[]>([]);
  let error = $state('');
  // Remembered on this device (docs/ui-flows/stock/print-a-label.md).
  const SIZE_KEY = 'procedures.labelSize';
  const saved = localStorage.getItem(SIZE_KEY);
  let size = $state<SizeId>(SIZES.some((s) => s.id === saved) ? (saved as SizeId) : 'dk62');
  $effect(() => localStorage.setItem(SIZE_KEY, size));
  let thickness = $state('0.2');

  $effect(() => {
    if (!open) return;
    const recs = records;
    untrack(async () => {
      labels = [];
      error = '';
      try {
        const codes = await inventory(workspaceId).qrCodes(recs.map((r) => ({ kind: r.kind, id: r.id })));
        labels = recs.map((r, i) => ({ ...r, url: `${location.origin}/q/${codes[i]!.code}` }));
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    });
  });

  const base = $derived(fileName(labels.length === 1 ? `${labels[0]!.ipn || labels[0]!.name}${labels[0]!.extra ? `_${labels[0]!.extra}` : ''}` : `${labels.length}_labels`));
  const preview = $derived(labels.length ? `data:image/svg+xml;charset=utf-8,${encodeURIComponent(toSvg(pages(labels.slice(0, 1), sizeOf(size))))}` : '');
  const sheetNote = $derived.by(() => {
    const s = sizeOf(size);
    if (labels.length < 2) return '';
    return s.sheet ? `${labels.length} labels on ${Math.ceil(labels.length / (s.sheet.cols * s.sheet.rows))} sheet(s).` : `${labels.length} labels, one per page.`;
  });

  async function save(kind: 'svg' | 'png' | 'pdf' | 'qr' | 'txt' | 'stl' | '3mf') {
    error = '';
    try {
      const ps = pages(labels, sizeOf(size));
      const t = Number(thickness);
      switch (kind) {
        case 'svg':
          return download(`${base}.svg`, toSvg(ps), 'image/svg+xml');
        case 'png':
          return download(`${base}.png`, await toPng(ps), 'image/png');
        case 'pdf':
          return download(`${base}.pdf`, toPdf(ps), 'application/pdf');
        case 'qr':
          return download(`${base}_qr.svg`, toSvg(labels.map((l) => qrOnlyPage(l.url))), 'image/svg+xml');
        case 'txt':
          return download(`${base}.txt`, toText(labels), 'text/plain');
        case 'stl':
          return download(`${base}.stl`, toStl(labelMesh(labels, t)), 'model/stl');
        case '3mf':
          return download(`${base}.3mf`, to3mf(labelMesh(labels, t)), 'model/3mf');
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
</script>

<Dialog bind:open {title}>
  <div class="stack label-dialog">
    {#if !labels.length && !error}
      <p class="muted">Making the label…</p>
    {:else if labels.length}
      <label>
        Label size
        <select bind:value={size}>{#each SIZES as s (s.id)}<option value={s.id}>{s.title}</option>{/each}</select>
      </label>
      <img class="label-preview" src={preview} alt={`Preview: ${labels[0]!.ipn} ${labels[0]!.name}`} />
      {#if sheetNote}<p class="small muted">{sheetNote}</p>{/if}
      <div class="row wrap">
        <button class="button primary" onclick={() => save('pdf')}>PDF</button>
        <button class="button" onclick={() => save('png')}>PNG</button>
        <button class="button" onclick={() => save('svg')}>SVG</button>
        <button class="button" onclick={() => save('qr')}>QR only (SVG)</button>
        <button class="button" onclick={() => save('txt')}>Text (.txt)</button>
      </div>
      <fieldset class="stack-tight">
        <legend>3D-printed text (no QR)</legend>
        <p class="small muted">4 mm letters for a 0.4 mm nozzle. Scale it in the slicer if you need it bigger.</p>
        <div class="row wrap">
          <label>Thickness <select bind:value={thickness}><option value="0.2">0.2 mm</option><option value="0.1">0.1 mm</option></select></label>
          <button class="button" onclick={() => save('stl')}>STL</button>
          <button class="button" onclick={() => save('3mf')}>3MF</button>
        </div>
      </fieldset>
      <p class="small muted">The QR code opens this {labels[0]!.kind === 'item' ? 'stock item' : labels[0]!.kind} for anyone in the workspace, even after re-filing.</p>
    {/if}
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  </div>
</Dialog>
