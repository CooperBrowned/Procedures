<script lang="ts">
  import { outlineBox, type Cut, type Size } from './raw';

  // RAW-05: the dimensioned drawing of a cut. The part used is red, what's left green, the kerf
  // grey, and the cut planes dashed. Bars are drawn from the side (not to scale across, so a
  // thin rod stays visible), plate and sheet from above. Every size is in inches with mm below.
  let { piece, cut, kerf }: { piece: Size; cut: Cut; kerf: string } = $props();

  type Box = { x: number; y: number; w: number; h: number; kind: 'piece' | 'used' | 'rest' | 'kerf' };
  type Dim = { x1: number; y1: number; x2: number; y2: number; mm: number; side: 'above' | 'below' | 'left' | 'right'; kind: 'used' | 'rest' | 'all' };
  type Line = { x1: number; y1: number; x2: number; y2: number };

  const W = 520;
  const M = { l: 90, r: 104, t: 50, b: 68 };

  const model = $derived.by(() => {
    const k = Number(kerf);
    const boxes: Box[] = [];
    const dims: Dim[] = [];
    const planes: Line[] = [];
    const inner: Line[] = [];
    let mw = 1;
    let mh = 1;
    let note = '';
    let top = false;
    if (piece.shape === 'round' || piece.shape === 'tube' || piece.shape === 'block') {
      // Along the bar (or the block's cut axis), and across it.
      let along: number;
      let across: number;
      let used: number;
      if (piece.shape === 'block') {
        const p = [Number(piece.l), Number(piece.w), Number(piece.h)];
        const a = cut.at.at === 'axis' ? cut.at.axis : 0;
        const others = [0, 1, 2].filter((i) => i !== a).sort((i, j) => p[j]! - p[i]!);
        along = p[a]!;
        across = p[others[0]!]!;
        const u = cut.used.shape === 'block' ? [Number(cut.used.l), Number(cut.used.w), Number(cut.used.h)][a]! : along;
        used = u;
        note = `Seen from the side; ${fmt(p[others[1]!]!)} deep.`;
      } else {
        along = Number(piece.l);
        across = piece.shape === 'round' ? Number(piece.d) : Number(piece.od);
        used = cut.used.shape === 'round' || cut.used.shape === 'tube' ? Number(cut.used.l) : along;
        if (piece.shape === 'tube') {
          const wall = Number(piece.wall);
          inner.push({ x1: 0, y1: wall, x2: along, y2: wall }, { x1: 0, y1: across - wall, x2: along, y2: across - wall });
        }
      }
      mw = along;
      mh = across;
      const kk = Math.min(k, Math.max(0, along - used));
      boxes.push({ x: 0, y: 0, w: along, h: across, kind: 'piece' });
      boxes.push({ x: 0, y: 0, w: used, h: across, kind: 'used' });
      if (kk > 0) boxes.push({ x: used, y: 0, w: kk, h: across, kind: 'kerf' });
      if (cut.rest) boxes.push({ x: used + kk, y: 0, w: along - used - kk, h: across, kind: 'rest' });
      if (used < along) planes.push({ x1: used + kk / 2, y1: -across * 0.25, x2: used + kk / 2, y2: across * 1.25 });
      dims.push({ x1: 0, y1: 0, x2: used, y2: 0, mm: used, side: 'above', kind: 'used' });
      if (cut.rest) dims.push({ x1: used + kk, y1: 0, x2: along, y2: 0, mm: along - used - kk, side: 'above', kind: 'rest' });
      dims.push({ x1: 0, y1: across, x2: along, y2: across, mm: along, side: 'below', kind: 'all' });
      dims.push({ x1: along, y1: 0, x2: along, y2: across, mm: across, side: 'right', kind: 'all' });
    } else {
      // Plate and sheet: from above, in the piece's own coordinates.
      top = true;
      const all = outlineBox(piece.outline);
      mw = all.l;
      mh = all.w;
      const shift = (r: { x: string; y: string; w: string; h: string }, kind: Box['kind']): Box => ({ x: Number(r.x) - all.x, y: Number(r.y) - all.y, w: Number(r.w), h: Number(r.h), kind });
      for (const r of piece.outline) boxes.push(shift(r, 'kerf'));
      if (cut.rest && 'outline' in cut.rest) for (const r of cut.rest.outline) boxes.push(shift(r, 'rest'));
      const u = 'outline' in cut.used ? cut.used.outline[0] : undefined;
      if (u) {
        const b = shift(u, 'used');
        boxes.push(b);
        // The saw lines: the used piece's edges that aren't the plate's own edges.
        if (b.x + b.w < mw - 1e-6) planes.push({ x1: b.x + b.w + k / 2, y1: b.y - mh * 0.08, x2: b.x + b.w + k / 2, y2: b.y + b.h + k + mh * 0.08 });
        if (b.x > 1e-6) planes.push({ x1: b.x - k / 2, y1: b.y - mh * 0.08, x2: b.x - k / 2, y2: b.y + b.h + k + mh * 0.08 });
        if (b.y + b.h < mh - 1e-6) planes.push({ x1: b.x - mw * 0.08, y1: b.y + b.h + k / 2, x2: b.x + b.w + k + mw * 0.08, y2: b.y + b.h + k / 2 });
        if (b.y > 1e-6) planes.push({ x1: b.x - mw * 0.08, y1: b.y - k / 2, x2: b.x + b.w + k + mw * 0.08, y2: b.y - k / 2 });
        dims.push({ x1: b.x, y1: b.y, x2: b.x + b.w, y2: b.y, mm: b.w, side: 'above', kind: 'used' });
        dims.push({ x1: b.x, y1: b.y, x2: b.x, y2: b.y + b.h, mm: b.h, side: 'left', kind: 'used' });
      }
      if (cut.rest && 'outline' in cut.rest) {
        const rb = outlineBox(cut.rest.outline);
        const rx = rb.x - all.x;
        const ry = rb.y - all.y;
        dims.push({ x1: rx, y1: ry + rb.w, x2: rx + rb.l, y2: ry + rb.w, mm: rb.l, side: 'below', kind: 'rest' });
        dims.push({ x1: rx + rb.l, y1: ry, x2: rx + rb.l, y2: ry + rb.w, mm: rb.w, side: 'right', kind: 'rest' });
      }
      if (piece.shape === 'plate') note = `Seen from above; ${fmt(Number(piece.t))} thick.`;
    }
    return { boxes, dims, planes, inner, mw, mh, note, top };
  });

  // Scale: true to size for plate and sheet; bars keep at least 36 px across.
  const view = $derived.by(() => {
    const sx = (W - M.l - M.r) / model.mw;
    const sy = model.top ? Math.min(sx, 260 / model.mh) : Math.min(Math.max(sx, 36 / model.mh), 160 / model.mh);
    const s = model.top ? Math.min(sx, sy) : sx;
    const yS = model.top ? s : sy;
    return { sx: s, sy: yS, h: model.mh * yS + M.t + M.b, distorted: !model.top && Math.abs(yS - s) / s > 0.05 };
  });
  const X = (x: number) => M.l + x * view.sx;
  const Y = (y: number) => M.t + y * view.sy;

  function fmt(mm: number) {
    return `${(mm / 25.4).toFixed(3)} in (${mm.toFixed(2)} mm)`;
  }
  const FILL = { piece: '#98a2b3', kerf: '#98a2b3', used: '#d92d20', rest: '#12b76a' } as const;
  const COLOR = { used: '#b42318', rest: '#067647', all: 'var(--text)' } as const;

  // Where each dimension's line and text go, in px.
  function placed(d: Dim, i: number) {
    const gap = 18 + (d.kind === 'all' && i > 0 ? 14 : 0);
    const x1 = X(d.x1);
    const x2 = X(d.x2);
    const y1 = Y(d.y1);
    const y2 = Y(d.y2);
    switch (d.side) {
      case 'above':
        return { line: { x1, y1: y1 - gap, x2, y2: y1 - gap }, ext: [{ x1, y1, x2: x1, y2: y1 - gap - 4 }, { x1: x2, y1: y2, x2, y2: y2 - gap - 4 }], tx: (x1 + x2) / 2, t1: y1 - gap - 18, t2: y1 - gap - 5, anchor: 'middle' };
      case 'below':
        return { line: { x1, y1: y1 + gap, x2, y2: y1 + gap }, ext: [{ x1, y1, x2: x1, y2: y1 + gap + 4 }, { x1: x2, y1: y2, x2, y2: y2 + gap + 4 }], tx: (x1 + x2) / 2, t1: y1 + gap + 15, t2: y1 + gap + 28, anchor: 'middle' };
      case 'left':
        return { line: { x1: x1 - gap, y1, x2: x1 - gap, y2 }, ext: [{ x1, y1, x2: x1 - gap - 4, y2: y1 }, { x1, y1: y2, x2: x1 - gap - 4, y2 }], tx: x1 - gap - 6, t1: (y1 + y2) / 2 - 2, t2: (y1 + y2) / 2 + 12, anchor: 'end' };
      case 'right':
        return { line: { x1: x1 + gap, y1, x2: x1 + gap, y2 }, ext: [{ x1, y1, x2: x1 + gap + 4, y2: y1 }, { x1, y1: y2, x2: x1 + gap + 4, y2 }], tx: x1 + gap + 6, t1: (y1 + y2) / 2 - 2, t2: (y1 + y2) / 2 + 12, anchor: 'start' };
    }
  }
  const inch = (mm: number) => `${(mm / 25.4 + 1e-9).toFixed(3)} in`;
  const milli = (mm: number) => `${(mm + 1e-9).toFixed(2)} mm`;
</script>

<svg class="cut-drawing" viewBox={`0 0 ${W} ${Math.ceil(view.h)}`} role="img" aria-label="Cut drawing">
  <defs>
    <marker id="cut-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
      <path d="M0 0 L10 5 L0 10 z" fill="#667085" />
    </marker>
  </defs>
  {#each model.boxes as b, i (i)}
    <rect x={X(b.x)} y={Y(b.y)} width={Math.max(1, b.w * view.sx)} height={Math.max(1, b.h * view.sy)} fill={FILL[b.kind]} fill-opacity={b.kind === 'piece' || b.kind === 'kerf' ? 0.45 : 0.85} stroke={b.kind === 'used' ? '#1d2939' : 'none'} stroke-width="1" data-kind={b.kind} />
  {/each}
  {#each model.inner as l, i (i)}
    <line x1={X(l.x1)} y1={Y(l.y1)} x2={X(l.x2)} y2={Y(l.y2)} stroke="#1d2939" stroke-dasharray="3 3" stroke-width="1" />
  {/each}
  {#each model.planes as l, i (i)}
    <line x1={X(l.x1)} y1={Y(l.y1)} x2={X(l.x2)} y2={Y(l.y2)} stroke="#1d2939" stroke-dasharray="8 4 2 4" stroke-width="1.5" data-kind="plane" />
  {/each}
  {#each model.dims as d, i (i)}
    {@const p = placed(d, i)}
    <g style:stroke={COLOR[d.kind]} data-kind={`dim-${d.kind}`}>
      {#each p.ext as e, j (j)}<line x1={e.x1} y1={e.y1} x2={e.x2} y2={e.y2} stroke-width="0.75" opacity="0.6" />{/each}
      <line x1={p.line.x1} y1={p.line.y1} x2={p.line.x2} y2={p.line.y2} stroke-width="1" marker-start="url(#cut-arrow)" marker-end="url(#cut-arrow)" />
    </g>
    <text x={p.tx} y={p.t1} text-anchor={p.anchor} style:fill={COLOR[d.kind]} font-weight="600" data-dim={d.kind}>{inch(d.mm)}</text>
    <text x={p.tx} y={p.t2} text-anchor={p.anchor} style:fill={COLOR[d.kind]} style:font-size="11px" opacity="0.8">{milli(d.mm)}</text>
  {/each}
</svg>
<div class="cut-legend small">
  <span><span class="swatch swatch-used"></span>Used</span>
  <span><span class="swatch swatch-rest"></span>{cut.rest ? 'Left' : 'No usable rest'}</span>
  <span><span class="swatch swatch-kerf"></span>Kerf and scrap</span>
  <span>– · – cut</span>
  {#if model.note}<span class="muted">{model.note}</span>{/if}
  {#if view.distorted}<span class="muted">Not to scale across.</span>{/if}
</div>
