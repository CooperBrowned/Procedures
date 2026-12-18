<script lang="ts">
  import { untrack } from 'svelte';
  import type * as Y from 'yjs';
  import { inventory, type PartSummary } from '../inventory/api';
  import BlankForm from '../inventory/BlankForm.svelte';
  import PartPicker from '../inventory/PartPicker.svelte';
  import FitChoice from '../inventory/FitChoice.svelte';
  import { blankText, sameBlank, type Blank } from '../inventory/raw';
  import { emptyMake, type MakeLine, type MakeSpec } from './content';
  import { setMake } from './doc';
  import type { MakeState } from './make.svelte';
  import { router } from '../router.svelte';

  // MAKE-01/02: what this procedure makes, and what it uses beyond the outputs' BOMs. The server
  // works out the full list of inputs and checks it (MAKE-03); this panel shows that answer.
  // Without a doc it is the read-only view of a locked revision: open, and only what's declared.
  let { doc, make, editable }: { doc?: Y.Doc; make: MakeState; editable: boolean } = $props();
  const locked = $derived(!doc);

  type ListKey = 'outputs' | 'materials' | 'installs' | 'uninstalls';
  // Things used beyond the BOM ("materials") aren't a section of their own: they are extra rows
  // of the "Each run uses" table, added with its + row, so it's clear they're on top of the BOM.
  const SECTIONS: { key: ListKey; title: string; hint: string; add: string }[] = [
    { key: 'outputs', title: 'Makes', hint: 'What a run of this procedure produces. Its BOM decides what gets used.', add: 'Add something it makes' },
    { key: 'installs', title: 'Installs', hint: 'Serial-numbered parts fitted into something (an upgrade or repair).', add: 'Add a part it installs' },
    { key: 'uninstalls', title: 'Removes', hint: 'Serial-numbered parts taken out (teardown or repair). They go back into storage.', add: 'Add a part it removes' },
  ];

  const spec = $derived(make.spec ?? emptyMake());
  const empty = $derived(!make.spec || (spec.outputs.length + spec.materials.length + spec.installs.length + spec.uninstalls.length === 0 && !spec.build_hours));
  let open = $state(untrack(() => !doc));
  let error = $state('');

  function save(next: MakeSpec) {
    const isEmpty = next.outputs.length + next.materials.length + next.installs.length + next.uninstalls.length === 0 && !next.build_hours;
    if (doc) setMake(doc, isEmpty ? null : next);
  }

  // RAW-09: a raw material it uses waits for the size of the blank cut from it.
  let pendingRaw = $state<PartSummary | null>(null);
  function addRaw(p: PartSummary, blank: Blank, qty: string) {
    pendingRaw = null;
    save({ ...spec, materials: [...spec.materials, { part_id: p.id, revision_id: null, qty, name: p.name, ipn: p.ipn, blank }] });
  }

  async function add(key: ListKey, p: PartSummary) {
    error = '';
    if (!make.workspaceId) return;
    if (key === 'materials' && p.kind === 'raw' && p.shape) return void (pendingRaw = p);
    let revision_id: string | null = null;
    let ipn = p.ipn;
    if (p.kind === 'designed') {
      try {
        const d = await inventory(make.workspaceId).part(p.id);
        const revs = d.part.revisions;
        const r = [...revs].reverse().find((x) => x.locked) ?? revs.at(-1);
        revision_id = r?.id ?? null;
        ipn = r?.ipn ?? ipn;
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
        return;
      }
    }
    const line: MakeLine = { part_id: p.id, revision_id, qty: '1', name: p.name, ipn };
    save({ ...spec, [key]: [...spec[key], line] });
  }

  // "New build procedure" on a part opens a new procedure with ?makes=<part> (link-a-procedure-to-
  // what-it-builds.md): Makes starts as that part, with the card open.
  let prefilled = false;
  $effect(() => {
    const partId = router.param('makes');
    if (prefilled || !partId || !editable || !make.workspaceId) return;
    prefilled = true;
    const q = new URLSearchParams(router.search);
    q.delete('makes');
    router.go(`${router.path}${q.size ? `?${q}` : ''}`, { replace: true });
    if (spec.outputs.length) return;
    inventory(make.workspaceId)
      .part(partId)
      .then((d) => {
        open = true;
        return add('outputs', d.summary);
      })
      .catch((e) => (error = e instanceof Error ? e.message : String(e)));
  });

  const remove = (key: ListKey, i: number) => save({ ...spec, [key]: spec[key].filter((_, j) => j !== i) });
  function setQty(key: ListKey, i: number, qty: string) {
    const v = qty.trim();
    if (!/^\d*\.?\d+$/.test(v) || Number(v) <= 0) {
      error = 'Quantities are positive numbers, like 2 or 0.5.';
      return;
    }
    error = '';
    save({ ...spec, [key]: spec[key].map((l, j) => (j === i ? { ...l, qty: v } : l)) });
  }
  function setHours(v: string) {
    const h = v.trim();
    if (h && !/^\d*\.?\d+$/.test(h)) {
      error = 'Build time is a number of hours, like 1.5.';
      return;
    }
    error = '';
    save({ ...spec, build_hours: h || null });
  }

  // Ask the server for the derived inputs whenever the declaration or a linked check changes.
  let loading = $state(false);
  $effect(() => {
    const s = make.spec;
    const checks = make.checks;
    const ws = make.workspaceId;
    if (!ws || !s) {
      make.derived = null;
      return;
    }
    const t = setTimeout(async () => {
      loading = true;
      try {
        make.derived = await inventory(ws).deriveMake(s, checks);
      } catch {
        // Offline or no access: keep the last answer.
      } finally {
        loading = false;
      }
    }, 300);
    return () => clearTimeout(t);
  });

  const unitOf = (partId: string) => make.derived?.inputs.find((i) => i.part_id === partId)?.unit ?? make.derived?.outputs.find((o) => o.part_id === partId)?.unit ?? '';
  const exclude = (key: ListKey) => spec[key].map((l) => l.part_id);

  // A derived input that is exactly one of the extra lines (not also on a BOM) shows as that line.
  type In = { part_id: string; mode: string; via_mix: string | null; qty: string; blank?: Blank | null };
  const extraOf = (i: In) =>
    i.mode === 'consume' && !i.via_mix ? spec.materials.find((m) => m.part_id === i.part_id && sameBlank(m.blank, i.blank)) : undefined;
  const isPureExtra = (i: In) => {
    const m = extraOf(i);
    return !!m && Number(m.qty) === Number(i.qty);
  };
  const bomRows = $derived((make.derived?.inputs ?? []).filter((i) => !isPureExtra(i)));
  const stockOf = (partId: string, blank?: Blank | null) =>
    make.derived?.inputs.find((i) => i.part_id === partId && i.mode === 'consume' && !i.via_mix && sameBlank(i.blank, blank));
  const blanks = (n: string) => (n === '1' ? 'blank' : 'blanks');

  // BOM-10: a serial part from a BOM is fitted or used up as its BOM says, unless this procedure
  // chooses the other way. Choosing the BOM's own way again drops the choice.
  function setFit(partId: string, bomMode: string | null | undefined, usedUp: boolean) {
    const rest = (spec.fit ?? []).filter((f) => f.part_id !== partId);
    const bomUsedUp = bomMode === 'consume';
    save({ ...spec, fit: usedUp === bomUsedUp ? rest : [...rest, { part_id: partId, used_up: usedUp }] });
  }
  const showUses = $derived(editable || bomRows.length > 0 || spec.materials.length > 0);

  // MAKE-14: a new revision of a procedure starts with the part revisions the last one used; when
  // newer ones are locked, one tap moves every line to the latest.
  const LIST_OF: Record<string, ListKey> = { makes: 'outputs', uses: 'materials', installs: 'installs', removes: 'uninstalls' };
  const stale = $derived(make.derived?.stale ?? []);
  // The notice above says what's superseded, with the fix; the notes needn't say it again.
  const notesShown = $derived((make.derived?.notes ?? []).filter((n) => !(editable && stale.length && n.includes('a superseded revision:'))));
  function bumpAll() {
    const next: MakeSpec = { ...spec };
    for (const key of ['outputs', 'materials', 'installs', 'uninstalls'] as ListKey[]) {
      next[key] = spec[key].map((l) => {
        const s = stale.find((x) => LIST_OF[x.list] === key && x.part_id === l.part_id);
        return s ? { ...l, revision_id: s.to_revision_id, ipn: s.to_ipn } : l;
      });
    }
    save(next);
  }

  // The closed panel's one line: everything declared, so a locked revision reads at a glance.
  const names = (l: MakeLine[]) => l.map((x) => (Number(x.qty) === 1 ? x.name : `${x.qty} × ${x.name}`)).join(', ');
  const summary = $derived(
    [
      spec.outputs.length || !(spec.installs.length || spec.uninstalls.length) ? `Makes ${spec.outputs.length ? names(spec.outputs) : 'nothing'}` : '',
      spec.installs.length ? `installs ${names(spec.installs)}` : '',
      spec.uninstalls.length ? `removes ${names(spec.uninstalls)}` : '',
      make.derived?.inputs.length ? `uses ${make.derived.inputs.length} part${make.derived.inputs.length === 1 ? '' : 's'}` : '',
    ]
      .filter(Boolean)
      .join(' · ')
      .replace(/^./, (c) => c.toUpperCase()),
  );
</script>

{#if make.workspaceId && editable && stale.length}
  <div class="notice stack-tight make-stale" role="status" data-testid="make-stale">
    <strong>{stale.length === 1 ? 'A part this uses has' : `${stale.length} parts this uses have`} a newer revision</strong>
    <ul class="small">
      {#each stale as s (s.list + s.part_id)}<li>{s.name}: Rev {s.from} → Rev {s.to}</li>{/each}
    </ul>
    <div><button type="button" class="button small primary" onclick={bumpAll}>Bump all to latest</button></div>
  </div>
{/if}
{#if make.workspaceId && !(locked && empty)}
  <details class="card make-panel" bind:open>
    <summary>
      <strong>Parts</strong>
      <span class="small muted">
        {#if empty}This procedure doesn’t make or use stock.
        {:else}{summary}{/if}
      </span>
      {#if make.derived?.problems.length}<span class="tag tag-warn">{make.derived.problems.length} {locked ? 'problem' + (make.derived.problems.length === 1 ? '' : 's') : 'to fix before locking'}</span>{/if}
    </summary>
    <div class="stack">
      {#if empty}
        <p class="small muted">
          If this procedure builds something, add what it makes: finishing a run then adds it to stock and uses up what its BOM lists. A teardown or repair
          can instead list parts it removes or installs, with nothing made.
        </p>
      {/if}
      {#each SECTIONS.filter((x) => !locked || spec[x.key].length) as sec (sec.key)}
        <section class="stack-tight" aria-labelledby={`make-${sec.key}`}>
          <h3 id={`make-${sec.key}`} class="small">{sec.title}</h3>
          {#if spec[sec.key].length}
            <ul class="list make-lines">
              {#each spec[sec.key] as l, i (l.part_id + i)}
                <li class="row">
                  <span class="grow">{l.name} <span class="small muted">{l.ipn}</span></span>
                  {#if locked}
                    <span>{l.qty} {unitOf(l.part_id)}</span>
                  {:else}
                    <label class="row">
                      <span class="sr-only">Quantity of {l.name}</span>
                      <input class="short" inputmode="decimal" value={l.qty} readonly={!editable} onchange={(e) => setQty(sec.key, i, (e.currentTarget as HTMLInputElement).value)} />
                      <span class="small muted">{unitOf(l.part_id)}</span>
                    </label>
                  {/if}
                  {#if editable}<button class="button icon" aria-label={`Remove ${l.name}`} onclick={() => remove(sec.key, i)}>✕</button>{/if}
                </li>
              {/each}
            </ul>
          {:else}
            <p class="small muted">{sec.hint}</p>
          {/if}
          {#if editable}
            <PartPicker workspaceId={make.workspaceId} label={sec.add} kind={sec.key === 'outputs' ? 'designed' : undefined} exclude={exclude(sec.key)} onpick={(p) => add(sec.key, p)} />
          {/if}
        </section>
      {/each}
      {#if locked && spec.build_hours}
        <p class="small">Build time per run: {spec.build_hours} h</p>
      {:else if !locked}
      <label class="row">
        <span>Build time per run (hours)</span>
        <input class="short" inputmode="decimal" value={spec.build_hours ?? ''} readonly={!editable} placeholder="optional" onchange={(e) => setHours((e.currentTarget as HTMLInputElement).value)} />
      </label>
      {/if}
      {#if error}<p class="field-error" role="alert">{error}</p>{/if}

      {#if showUses}
        <section class="stack-tight" aria-labelledby="make-uses">
          <h3 id="make-uses" class="small">Each run uses {#if loading}<span class="muted">(updating…)</span>{/if}</h3>
          {#if bomRows.length || spec.materials.length}
            <table class="bom-table make-uses">
              <thead><tr><th>Part</th><th>Qty</th><th>In stock</th><th></th></tr></thead>
              <tbody>
                {#each bomRows as i (i.key)}
                  <tr class:short={i.short !== '0'}>
                    <td>{i.name}{#if i.via_mix} <span class="small muted">in {i.via_mix}</span>{/if}{#if i.split} <span class="tag tag-muted" title="What this makes is split out of it: as many as the part that needs most asks for">split into what it makes</span>{:else if i.bom_mode}
                        <FitChoice name={i.name ?? ''} usedUp={i.mode === 'consume'} bomUsedUp={i.bom_mode === 'consume'} {editable} onchange={(u) => setFit(i.part_id, i.bom_mode, u)} />
                      {:else if i.mode !== 'consume'} <span class="tag tag-muted">{i.mode === 'install' ? 'installs' : 'removes'}</span>{/if}{#if extraOf(i)} <span class="small muted">(includes {extraOf(i)?.qty} not on the BOM)</span>{/if}{#if i.blank}<div class="small muted" data-testid="uses-blank">Blank {blankText(i.blank)}</div>{/if}</td>
                    <td data-label="Each run">{i.qty} {i.blank ? blanks(i.qty) : (i.unit ?? '')}</td>
                    <td data-label="In stock">{i.have} {i.blank ? blanks(i.have) : (i.unit ?? '')}{#if Number(i.have_preferred) > 0} <span class="small muted" data-testid="uses-preferred">({i.have_preferred} preferred)</span>{/if}</td>
                    <td>{#if i.short !== '0'}<span class="range-out">Short {i.short}</span>{/if}</td>
                  </tr>
                {/each}
                {#each spec.materials as l, n (l.part_id + n)}
                  {@const st = stockOf(l.part_id, l.blank)}
                  <tr class="extra-row" class:short={!!st && isPureExtra(st) && st.short !== '0'}>
                    <td>{l.name} <span class="tag tag-muted">not on the BOM</span>{#if l.blank}<div class="small muted" data-testid="uses-blank">Blank {blankText(l.blank)}</div>{/if}</td>
                    <td data-label="Each run">
                      {#if locked}
                        {l.qty} {unitOf(l.part_id)}
                      {:else}
                        <label class="row">
                          <span class="sr-only">Quantity of {l.name}</span>
                          <input class="short" inputmode="decimal" value={l.qty} readonly={!editable} onchange={(e) => setQty('materials', n, (e.currentTarget as HTMLInputElement).value)} />
                          <span class="small muted">{unitOf(l.part_id)}</span>
                        </label>
                      {/if}
                    </td>
                    <td data-label="In stock">{#if st}{st.have} {st.blank ? blanks(st.have) : (st.unit ?? '')}{#if Number(st.have_preferred) > 0} <span class="small muted">({st.have_preferred} preferred)</span>{/if}{/if}</td>
                    <td>
                      <span class="row extra-actions">
                        {#if st && isPureExtra(st) && st.short !== '0'}<span class="range-out">Short {st.short}</span>{/if}
                        {#if editable}<button class="button icon" aria-label={`Remove ${l.name}`} onclick={() => remove('materials', n)}>✕</button>{/if}
                      </span>
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else if !spec.outputs.length}
            <p class="small muted">Add what it makes above and its BOM fills this in.</p>
          {/if}
          {#if editable}
            <div class="uses-add">
              <PartPicker workspaceId={make.workspaceId} label="+ Add something not on the BOM (glue, sandpaper…)" exclude={exclude('materials')} onpick={(p) => add('materials', p)} />
              {#if pendingRaw?.shape}
                {@const p = pendingRaw}
                <div class="card stack-tight">
                  <strong class="small">{p.name} is raw material: what size is cut for each run?</strong>
                  <BlankForm shape={p.shape!} name={p.name} saveLabel="Add" onsave={(b, q) => addRaw(p, b, q)} oncancel={() => (pendingRaw = null)} />
                </div>
              {/if}
            </div>
          {/if}
        </section>
      {/if}
      {#if make.derived?.problems.length}
        <ul class="stack-tight make-problems" aria-label={locked ? 'Problems' : 'To fix before locking'}>
          {#each make.derived.problems as p (p)}<li class="field-error">{p}</li>{/each}
        </ul>
      {/if}
      {#if notesShown.length}
        <ul class="stack-tight">
          {#each notesShown as n (n)}<li class="small muted">{n}</li>{/each}
        </ul>
      {/if}
    </div>
  </details>
{/if}
