<script lang="ts">
  import { untrack } from 'svelte';
  import Dialog from '../components/Dialog.svelte';
  import { inventory } from '../inventory/api';
  import { download, fileName } from './download';
  import { pages, qrOnlyPage, SIZES, sizeOf, toSvg, toText, type LabelData, type LabelRecord, type SizeId } from './layout';
  import { labelMesh, to3mf, toStl } from './mesh';
  import { toPdf } from './pdf';
  import { toPng } from './png';
  import { canPrintP21, canvasText, DENSITY_DEFAULT, DENSITY_MAX, DENSITY_MIN, dotsPreview, headBitmap, labelDots, printP21 } from './p21';

  // LBL-01..03: print or save labels for parts, stock items and locations. Everything is made
  // in the browser; the server only hands out each record's short link.
  let { open = $bindable(false), workspaceId, records, title = 'Labels' }: { open: boolean; workspaceId: string; records: LabelRecord[]; title?: string } = $props();

  let labels = $state<LabelData[]>([]);
  let error = $state('');
  // The P21 unless this device picked another size (docs/ui-flows/stock/print-a-label.md). Only a
  // pick is saved; the old key saved the default too, so it isn't read.
  const SIZE_KEY = 'procedures.labelSize.picked';
  const saved = localStorage.getItem(SIZE_KEY);
  let size = $state<SizeId>(SIZES.some((s) => s.id === saved) ? (saved as SizeId) : 'p21');
  const pickSize = () => localStorage.setItem(SIZE_KEY, size);
  let thickness = $state('0.2');

  // LBL-06: straight to a Nelko P21 over Bluetooth, where the browser can (Web Serial).
  const p21 = $derived(size === 'p21');
  const serialOk = canPrintP21();
  const DENSITY_KEY = 'procedures.p21Density';
  let density = $state(Math.min(DENSITY_MAX, Math.max(DENSITY_MIN, Number(localStorage.getItem(DENSITY_KEY)) || DENSITY_DEFAULT)));
  $effect(() => localStorage.setItem(DENSITY_KEY, String(density)));
  let printing = $state('');
  let printed = $state('');

  async function printDirect(choose = false) {
    error = '';
    printed = '';
    printing = 'Connecting to the printer…';
    try {
      const bitmaps = labels.map((l) => headBitmap(labelDots(l, canvasText)));
      await printP21(bitmaps, {
        density,
        choose,
        progress: (done, total) => (printing = total > 1 && done < total ? `Printed ${done} of ${total}…` : 'Printing…'),
      });
      printed = labels.length > 1 ? `Printed ${labels.length} labels.` : 'Printed.';
    } catch (e) {
      // Closing the browser's printer list without picking one isn't an error.
      if (!(e instanceof DOMException && e.name === 'NotFoundError')) error = e instanceof Error ? e.message : String(e);
    } finally {
      printing = '';
    }
  }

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

  const base = $derived(fileName(labels.length === 1 ? [labels[0]!.ipn || labels[0]!.name, labels[0]!.code ?? labels[0]!.category ?? labels[0]!.extra].filter(Boolean).join('_') : `${labels.length}_labels`));
  const preview = $derived(
    !labels.length ? '' : p21 ? dotsPreview(labelDots(labels[0]!, canvasText)) : `data:image/svg+xml;charset=utf-8,${encodeURIComponent(toSvg(pages(labels.slice(0, 1), sizeOf(size))))}`,
  );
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
        <select bind:value={size} onchange={pickSize}>{#each SIZES as s (s.id)}<option value={s.id}>{s.title}</option>{/each}</select>
      </label>
      <img class="label-preview" src={preview} alt={`Preview: ${labels[0]!.ipn} ${labels[0]!.name}`} />
      {#if sheetNote && !p21}<p class="small muted">{sheetNote}</p>{/if}
      {#if p21}
        {#if serialOk}
          <div class="row wrap">
            <button class="button primary" onclick={() => printDirect()} disabled={!!printing}>
              {printing ? 'Printing…' : labels.length > 1 ? `Print ${labels.length} on P21` : 'Print on P21'}
            </button>
            <label class="row">
              Darkness
              <select bind:value={density} aria-label="Darkness">
                {#each Array.from({ length: DENSITY_MAX - DENSITY_MIN + 1 }, (_, i) => i + DENSITY_MIN) as d (d)}<option value={d}>{d}</option>{/each}
              </select>
            </label>
            <button class="button small" onclick={() => printDirect(true)} disabled={!!printing}>Choose printer…</button>
          </div>
          <p class="small muted" role="status" aria-live="polite">
            {printing ||
              printed ||
              'Turn the P21 on (it doesn’t need to stay connected). The first time, pick it in the list the browser shows: on Windows it’s a “Standard Serial over Bluetooth link”. If you pick the wrong one, it says so. After that it prints straight away.'}
          </p>
        {:else}
          <p class="notice small">Printing straight to the P21 needs Chrome or Edge on a computer or an Android phone. On this device, save a PNG and print it from the Nelko app.</p>
        {/if}
      {/if}
      <div class="row wrap">
        <button class={['button', !p21 && 'primary']} onclick={() => save('pdf')}>PDF</button>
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
      {#if labels[0]!.kind === 'made'}
        <p class="small muted">The QR code opens the run until it’s completed, then the stock item it made, for anyone in the workspace.</p>
      {:else}
        <p class="small muted">The QR code opens this {labels[0]!.kind === 'item' ? 'stock item' : labels[0]!.kind} for anyone in the workspace, even after it moves category or place.</p>
      {/if}
    {/if}
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  </div>
</Dialog>
