<script lang="ts">
  import { childrenOf, pathOf, type Category, type Scheme, type YearTree } from './api';

  // IPN-12: "How to read our part numbers", drawn from a year's tree: an annotated example IPN
  // and the code table of every level. Self-contained SVG (fixed colours, white background) so
  // the download looks the same anywhere. All text goes in as text nodes (SEC-03).
  let { scheme, tree, workspaceName }: { scheme: Scheme; tree: YearTree; workspaceName: string } = $props();

  const CW = 20; // width of one character of the example IPN
  const COLORS: readonly string[] = ['#0b5cad', '#7b3fa0', '#b3261e', '#a65400', '#0f7b6c', '#5b6470', '#2f6f2f'];
  const color = (i: number) => COLORS[i % COLORS.length]!;
  const yy = $derived(String(tree.year).padStart(2, '0'));

  // The example: the first leaf, by code order.
  const example = $derived.by(() => {
    let parent: string | null = null;
    const path: Category[] = [];
    for (let i = 0; i < tree.level_widths.length; i++) {
      const first: Category | undefined = childrenOf(tree, parent)[0];
      if (!first) break;
      path.push(first);
      parent = first.id;
    }
    return path;
  });

  type Seg = { text: string; label: string; detail: string; color: string };
  // IPN-01: the part number (kind, number, revision) never changes; the category written beside
  // it (year and codes) is where the part is filed now, and can change.
  const segments = $derived.by((): Seg[] => {
    const m = scheme.raw_letter ?? 'M';
    const segs: Seg[] = [
      { text: scheme.designed_letter, label: 'Kind', detail: `${scheme.designed_letter} = designed (has revisions), ${scheme.catalogue_letter} = catalogue (bought as-is), ${scheme.mix_letter ?? 'R'} = recipe or mixture (never stocked), ${m} = material (its pieces are filed instead: ${m}00005 · 27CAS · LT3-1); procedures are numbered the same way with ${scheme.procedure_letter ?? 'P'} (${scheme.procedure_letter ?? 'P'}${'1'.padStart(scheme.number_width, '0')}A, and its runs ${scheme.procedure_letter ?? 'P'}${'1'.padStart(scheme.number_width, '0')}A RN3)`, color: color(0) },
      { text: '1'.padStart(scheme.number_width, '0'), label: 'Part number', detail: 'unique in the workspace, never reused; it stays when the part moves category', color: color(5) },
      { text: 'A', label: 'Revision', detail: 'designed parts only: A, B, … Z, AA …; others end at the number', color: color(6) },
      { text: ' · ', label: '', detail: '', color: '#888888' },
      { text: yy, label: 'Category: year', detail: `the year of the categories it's filed in (${yy} = 20${yy})`, color: color(1) },
    ];
    tree.level_widths.forEach((w, i) => {
      const c = example[i];
      segs.push({ text: c?.code ?? 'X'.repeat(w), label: `Category, level ${i + 1}`, detail: c ? `${c.code} = ${c.name} (${w} character${w === 1 ? '' : 's'}; see the table)` : `${w} character${w === 1 ? '' : 's'}`, color: color(2 + (i % 3)) });
    });
    return segs;
  });

  const placed = $derived.by(() => {
    let x = 40;
    return segments.map((s) => {
      const out = { ...s, x, w: s.text.length * CW };
      x += out.w;
      return out;
    });
  });
  const labelled = $derived(placed.filter((s) => s.label));

  const tables = $derived(
    tree.level_widths.map((w, i) => ({
      title: `Level ${i + 1} (${w} character${w === 1 ? '' : 's'})`,
      rows: tree.categories
        .filter((c) => pathOf(tree, c.id).length === i + 1)
        .map((c) => ({ code: pathOf(tree, c.id).map((p) => p.code).join(' · '), name: c.name }))
        .sort((a, b) => a.code.localeCompare(b.code)),
    })),
  );

  const TOP = 70;
  const LABEL_Y0 = TOP + 50;
  const LABEL_STEP = 40;
  const tablesY = $derived(LABEL_Y0 + labelled.length * LABEL_STEP + 30);
  const COL_W = 300;
  const ROW_H = 20;
  // Labels are estimated at 7 px a character; the tables take a column per level.
  const width = $derived(Math.max(820, 40 + tables.length * COL_W, ...placed.map((p) => p.x + 14 + Math.max(p.w, p.detail.length * 7) + 40)));
  const height = $derived(tablesY + 40 + Math.max(1, ...tables.map((t) => t.rows.length)) * ROW_H + 30);

  let svg: SVGSVGElement | undefined = $state();
  function download() {
    if (!svg) return;
    const blob = new Blob([`<?xml version="1.0" encoding="UTF-8"?>\n${new XMLSerializer().serializeToString(svg)}`], { type: 'image/svg+xml' });
    const a = document.createElement('a');
    a.href = URL.createObjectURL(blob);
    a.download = `part-numbers-${yy}.svg`;
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }
</script>

<p class="decoder-hint small muted">Wider than this screen: swipe it sideways, or download it.</p>
<div class="decoder card">
  <svg bind:this={svg} xmlns="http://www.w3.org/2000/svg" viewBox={`0 0 ${width} ${height}`} role="img" aria-labelledby="decoder-title" font-family="system-ui, -apple-system, Segoe UI, sans-serif">
    <title id="decoder-title">How to read {workspaceName}’s part numbers, year {yy}</title>
    <rect width={width} height={height} fill="#ffffff" />
    <text x="40" y="34" font-size="20" font-weight="700" fill="#1d1d1f">How to read our part numbers</text>
    <text x="40" y="56" font-size="13" fill="#5b6470">{workspaceName} · year {yy}</text>

    {#each placed as s, i (i)}
      {#each [...s.text] as ch, j (j)}
        <text x={s.x + j * CW + CW / 2} y={TOP + 24} text-anchor="middle" font-family="ui-monospace, SFMono-Regular, Consolas, monospace" font-size="30" font-weight="700" fill={s.color}>{ch}</text>
      {/each}
    {/each}
    {#each labelled as s, i (i)}
      {@const y = LABEL_Y0 + (labelled.length - 1 - i) * LABEL_STEP}
      <rect x={s.x + 2} y={TOP + 32} width={s.w - 4} height="3" fill={s.color} />
      <line x1={s.x + 6} y1={TOP + 35} x2={s.x + 6} y2={y - 4} stroke={s.color} stroke-width="1.5" />
      <text x={s.x + 14} y={y} font-size="14" font-weight="700" fill={s.color}>{s.label}</text>
      <text x={s.x + 14} y={y + 17} font-size="12.5" fill="#3a3f45">{s.detail}</text>
    {/each}

    {#each tables as t, i (i)}
      {@const x = 40 + i * COL_W}
      <text x={x} y={tablesY} font-size="14" font-weight="700" fill="#1d1d1f">{t.title}</text>
      {#if !t.rows.length}<text x={x} y={tablesY + 24} font-size="12.5" fill="#5b6470">No categories yet</text>{/if}
      {#each t.rows as r, j (j)}
        <text x={x} y={tablesY + 24 + j * ROW_H} font-size="12.5" font-family="ui-monospace, SFMono-Regular, Consolas, monospace" font-weight="700" fill={color(2 + (i % 3))}>{r.code}</text>
        <text x={x + 26 + i * 34} y={tablesY + 24 + j * ROW_H} font-size="12.5" fill="#1d1d1f">{r.name}</text>
      {/each}
    {/each}
  </svg>
  <div class="row"><button class="button" onclick={download}>Download SVG</button></div>
</div>
