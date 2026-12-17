<script lang="ts">
  import { savedFirst } from '../lib/offline/fresh';
  import Icon from '../lib/components/Icon.svelte';
  import NewProcedureDialog from '../lib/components/NewProcedureDialog.svelte';
  import { onDestroy, tick } from 'svelte';
  import { isNoAccess, workspaces, type Member, type WorkspaceDetail } from '../lib/api';
  import CopyPartDialog from '../lib/inventory/CopyPartDialog.svelte';
  import Dialog from '../lib/components/Dialog.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import Markdown from '../lib/components/Markdown.svelte';
  import Menu from '../lib/components/Menu.svelte';
  import LabelDialog from '../lib/labels/LabelDialog.svelte';
  import { bundleZip } from '../lib/exchange/bundle';
  import { saveFile, toCsv } from '../lib/exchange/csv';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { FORMS, hasContainers, inventory, missingRequired, requiredForm, partCode, money, paramTemplates, pathOf, TRACKING, type ItemView, type LedgerEntry, type Parameter, type Part, type PartDetail, type PartSummary, type ProcRef, type Revision, type TreeResponse, type UsedIn } from '../lib/inventory/api';
  import BomSection from '../lib/inventory/BomSection.svelte';
  import PartPhotos from '../lib/inventory/PartPhotos.svelte';
  import PartStock from '../lib/inventory/PartStock.svelte';
  import { InventoryLive } from '../lib/inventory/live.svelte';
  import CategoryPicker from '../lib/inventory/CategoryPicker.svelte';
  import LiveField from '../lib/inventory/LiveField.svelte';
  import SuppliersDialog from '../lib/inventory/SuppliersDialog.svelte';
  import { blankText, DEFAULT_KERF_MM, fmtLen, labelDetail, labelFields, pieceCode, lenIn, lenUnit, parseLen, shapeInfo } from '../lib/inventory/raw';
  import { navigate, router } from '../lib/router.svelte';
  import { formatTime } from '../lib/time';
  import { confirmAction, feedback } from '../lib/ui/feedback.svelte';
  import { setParam } from '../lib/urlstate';

  // PART-06..24: one part. Designed parts show one revision at a time; a locked revision is
  // frozen for good (PART-15) while part-level fields stay editable (PART-16). Editing is a mode
  // you switch on, and others see who is editing which field as they type (PART-22).
  let { id, partId }: { id: string; partId: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let tree = $state<TreeResponse | null>(null);
  let detail = $state<PartDetail | null>(null);
  let members = $state<Member[]>([]);
  let history = $state<LedgerEntry[] | null>(null);
  // PART-20, BOM-02: the parts whose BOMs use this one.
  let usedIn = $state<UsedIn[]>([]);
  // BOM-11: the parts split out of this one share its cost; together they should take all of it.
  const splitShare = $derived.by(() => {
    const s = usedIn.filter((u) => u.split);
    return s.length ? Math.round(s.reduce((n, u) => n + Number(u.split!.share), 0) * 1e6) / 1e6 : null;
  });
  let error = $state('');
  let noAccess = $state(false);
  let editing = $state(false);
  const dialogs = $state({ void: false, move: false, history: false, suppliers: false, pieceCat: false });

  // svelte-ignore state_referenced_locally
  const live = new InventoryLive(id);
  // svelte-ignore state_referenced_locally
  const api = inventory(id);
  onDestroy(() => live.close());

  const part = $derived(detail?.part ?? null);
  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin') && !part?.void);
  const isAdmin = $derived(ws?.role === 'admin' && !ws.archived);
  const designed = $derived(part?.kind === 'designed');
  const revParam = $derived(router.param('rev'));
  const rev = $derived.by((): Revision | null => {
    if (!part || part.kind !== 'designed') return null;
    return part.revisions.find((r) => r.letter === revParam) ?? part.revisions.find((r) => !r.locked) ?? part.revisions.at(-1) ?? null;
  });
  const draft = $derived(part?.revisions.find((r) => !r.locked) ?? null);
  const revEditable = $derived(canEdit && editing && !!rev && !rev.locked);
  const partEditable = $derived(canEdit && editing);
  // Description, form, factors and parameters belong to the revision for designed parts.
  const body = $derived(rev ?? part);
  // RAW-17: "app" is a change the app made itself (a one-time conversion).
  const who = (userId: string) => (userId === 'app' ? 'The app' : (members.find((m) => m.user_id === userId)?.name ?? members.find((m) => m.user_id === userId)?.email ?? 'Someone'));

  async function load() {
    try {
      const [w, t, d] = await Promise.all([workspaces.get(id), api.tree(), api.part(partId)]);
      ws = w;
      tree = t;
      detail = d;
      error = '';
      workspaces.members(id).then((m) => (members = m)).catch(() => {});
      loadUsedIn();
    } catch (e) {
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
    }
  }
  savedFirst(load);
  function loadUsedIn() {
    api.whereUsed(partId).then((u) => (usedIn = u)).catch(() => {});
    api.procedures(partId).then((p) => (procs = p)).catch(() => {});
  }
  // LBL-01..03
  let labelOpen = $state(false);
  // MAKE-03 prompt: locked procedures that make or use this part.
  let procs = $state<ProcRef[]>([]);
  let justLocked = $state<{ letter: string; id: string } | null>(null);
  const makesOlder = $derived(justLocked ? procs.filter((p) => p.role === 'output' && p.part_rev_id !== justLocked!.id) : []);
  const ROLE: Record<ProcRef['role'], string> = { output: 'makes it', material: 'uses it', input: 'uses it', install: 'installs it', uninstall: 'removes it' };
  // svelte-ignore state_referenced_locally
  live.view(partId);
  const off = live.on({
    part: (p, summary) => {
      if (p.id === partId && detail) detail = { ...detail, part: p, summary };
      if (dialogs.history) loadHistory();
    },
    tree: () => api.tree().then((t) => (tree = t)),
    parts: loadUsedIn,
    // BOM-06: Used in's "Enough for" follows this part's stock.
    stock: (parts) => parts.includes(partId) && loadUsedIn(),
  });
  onDestroy(off);

  async function act<T extends { part: Part }>(fn: () => Promise<T>, ok?: string) {
    try {
      const r = await fn();
      if (detail) detail = { ...detail, part: r.part, summary: 'summary' in r ? (r.summary as PartDetail['summary']) : detail.summary };
      if (ok) feedback.toast(ok);
      return r;
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
      return null;
    }
  }

  // Fields save as you leave them; say so, the way the procedure editor does.
  let saveState = $state<'saving' | 'saved' | 'failed' | null>(null);
  const save = (field: string, revision = false) => async (value: unknown) => {
    saveState = 'saving';
    try {
      const r = await api.setField(partId, field, value, revision ? rev?.id : null);
      if (detail) detail = { ...detail, part: r.part, summary: r.summary };
      saveState = 'saved';
    } catch (e) {
      saveState = 'failed';
      throw e;
    }
  };
  const optional = (v: string) => (v.trim() === '' ? null : v.trim());

  async function lock() {
    if (!draft) return;
    const ok = await confirmAction({
      title: `Lock Rev ${draft.letter}?`,
      // PART-15: the REV-04 dialog, every time.
      warning: 'THIS CANNOT BE UNDONE',
      message: `Rev ${draft.letter} (${draft.ipn}) becomes final: its description, BOM, form and parameters can never change again. Every part in its BOM must already be locked. Later changes go in a new revision.`,
      acknowledge: `I understand Rev ${draft.letter} can never be edited again`,
      confirmLabel: `Lock Rev ${draft.letter}`,
      danger: true,
    });
    const d = draft;
    if (ok && (await act(() => api.lock(partId, d.id), `Rev ${d.letter} locked`))) {
      justLocked = { letter: d.letter, id: d.id };
      loadUsedIn();
      setParam('rev', null);
    }
  }

  // Made by: one row per procedure (its latest revision that makes this part).
  const makers = $derived([...new Map(procs.filter((p) => p.role === 'output').map((p) => [p.procedure_id, p])).values()]);
  // Only each procedure's newest revision that uses the part; older ones are on the procedure's page.
  const users = $derived([...new Map(procs.filter((p) => p.role !== 'output').map((p) => [`${p.procedure_id}:${p.role}`, p])).values()]);
  // Numbers from the system it was imported from, for the revision on screen (read-only).
  // The same number with underscores (written that way before v0.3) still finds it, but isn't
  // worth showing as a different one.
  const bare = (ipn: string) => ipn.replaceAll('_', '').toUpperCase();
  const formerIpns = $derived(
    (part?.former_ipns ?? [])
      .filter((f) => (!f.revision_id || f.revision_id === rev?.id) && bare(f.ipn) !== bare(rev ? rev.ipn : (detail?.summary.ipn ?? '')))
      .map((f) => f.ipn),
  );
  const canCreateProcedure = $derived(canEdit);
  let buildDialog = $state(false);
  const newBuildProcedure = () => (buildDialog = true);

  // A section's own Edit button (edit-part-details.md): edit mode on, that section in view with its
  // first field focused. A revision-bound section of a locked revision offers Start Rev X instead.
  async function editSection(anchor: string, needsDraft: boolean) {
    if (needsDraft && rev?.locked) {
      await startRevision();
      if (!editing) return;
    } else editing = true;
    await tick();
    const el = document.getElementById(anchor);
    el?.scrollIntoView({ block: 'start', behavior: 'smooth' });
    const field = el?.parentElement?.parentElement?.querySelector<HTMLElement>(`[data-section="${anchor}"] input, [data-section="${anchor}"] textarea`);
    field?.focus({ preventScroll: true });
  }

  async function startRevision() {
    const latest = part?.revisions.at(-1);
    // PART-14.
    if (latest) {
      const next = String.fromCharCode(latest.letter.charCodeAt(0) + 1);
      const ok = await confirmAction({
        title: `Start Rev ${latest.letter.length === 1 && latest.letter < 'Z' ? next : 'a new revision'}?`,
        message: `This makes a draft you can edit. Nothing that uses Rev ${latest.letter} changes until the new revision is locked, and an unwanted draft can be marked inactive.`,
        confirmLabel: 'Start revision',
      });
      if (!ok) return;
    }
    const r = await act(() => api.startRevision(partId));
    if (r) {
      editing = true;
      setParam('rev', r.part.revisions.at(-1)!.letter);
    }
  }

  // Reversible, so no dialog: an Undo on the toast instead (docs/ui-flows/parts/retire-a-part.md).
  async function setObsolete(value: boolean) {
    const r = await act(() => api.setObsolete(partId, value));
    if (!r) return;
    feedback.toast(value ? 'Marked obsolete. It’s hidden from lists and pickers.' : 'No longer obsolete', 'info', { label: 'Undo', run: () => setObsolete(!value) });
  }

  // PART-20: the void dialog lists the stock that would be left on it.
  let voidStock = $state<ItemView[]>([]);
  function openVoid() {
    voidIpn = voidReason = voidError = '';
    voidStock = [];
    api
      .stock({ part: partId })
      .then((r) => (voidStock = r.filter((v) => v.item.status !== 'consumed' && v.item.status !== 'scrapped')))
      .catch(() => {});
    dialogs.void = true;
  }

  let copying = $state(false);
  const copy = () => (copying = true);

  let voidIpn = $state('');
  let voidReason = $state('');
  let voidError = $state('');
  async function doVoid(e: SubmitEvent) {
    e.preventDefault();
    try {
      const r = await api.void(partId, voidIpn, voidReason);
      if (detail) detail = { ...detail, part: r.part };
      dialogs.void = false;
      editing = false;
      feedback.toast('Part voided');
    } catch (err) {
      voidError = err instanceof Error ? err.message : String(err);
    }
  }

  // IPN-01: file it in another category; the number stays, what's written beside it changes,
  // so offer new labels for it and its stock.
  const move = $state<{ to: string; from: string | null; done: boolean; items: ItemView[] }>({ to: '', from: null, done: false, items: [] });
  function openMove() {
    Object.assign(move, { to: '', from: detail?.summary.category_code ?? null, done: false, items: [] });
    dialogs.move = true;
  }
  async function doMove(e: SubmitEvent) {
    e.preventDefault();
    if (!move.to || !(await act(() => api.moveCategory(partId, move.to)))) return;
    move.done = true;
    move.items = (await api.partStock(partId, { status: 'ok' }).catch(() => null))?.items ?? [];
  }
  // RAW-13: a material's default category for new pieces (any level, or none).
  let pieceCat = $state('');
  function openPieceCat() {
    pieceCat = part?.piece_category && tree && part.piece_category.year === tree.tree.year ? part.piece_category.category_id : '';
    dialogs.pieceCat = true;
  }
  async function savePieceCat(to: string) {
    if (await act(() => api.moveCategory(partId, to))) dialogs.pieceCat = false;
  }
  const pieceCatLabel = $derived.by(() => {
    const pc = part?.piece_category;
    if (!pc || !tree || pc.year !== tree.tree.year || !tree.info[pc.category_id]) return null;
    return { code: tree.info[pc.category_id]!.code, path: pathOf(tree.tree, pc.category_id).map((c) => c.name).join(' › ') };
  });

  const moveLabels = $derived(
    part && detail
      ? [
          { kind: 'part' as const, id: part.id, ipn: detail.summary.ipn, name: part.name, category: detail.summary.category_code },
          ...move.items.map((v) => ({ kind: 'item' as const, id: v.item.id, ipn: v.ipn, name: part!.name, code: pieceCode(v.item), ...labelFields(v.item, v.filed_code), detail: labelDetail(v.item) })),
        ]
      : [],
  );
  let moveLabelOpen = $state(false);

  async function loadHistory() {
    try {
      history = await api.history(partId);
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }

  // Parameters (PART-06): edited as a list, saved when a row loses focus.
  let params = $state<Parameter[]>([]);
  // Once you start changing the rows, they're yours until you stop editing: the part coming back
  // from a save (or its live echo) would otherwise wipe a value typed while its name saved, or a
  // row just added. Saves go one at a time, each sending the rows as they are when it starts: two
  // in flight could land in the wrong order and put back an older list.
  let paramsTouched = false;
  let paramSaves: Promise<void> = Promise.resolve();
  $effect(() => {
    const server = body?.parameters ?? [];
    if ((designed ? revEditable : partEditable) && paramsTouched) return;
    paramsTouched = false;
    params = server.map((p) => ({ ...p }));
  });
  function saveParams() {
    // The rows as they are now (a blur), not when the save gets its turn.
    const rows = JSON.stringify(params.filter((p) => p.name.trim()).map((p) => ({ name: p.name.trim(), value: p.value, unit: p.unit?.trim() || null })));
    paramSaves = paramSaves.then(() => saveParamsNow(rows));
    return paramSaves;
  }
  async function saveParamsNow(rows: string) {
    if (rows === JSON.stringify(body?.parameters ?? [])) return;
    try {
      await save('parameters', designed)(JSON.parse(rows));
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }

  // PART-06: required parameters this part lacks (filed before they became required, or
  // re-filed), when it's filed in this year's tree.
  const missingParams = $derived.by(() => {
    if (!tree || !detail || !body) return [];
    return detail.summary.year === tree.tree.year ? missingRequired(paramTemplates(tree.tree, detail.summary.category_id), body.parameters) : [];
  });
  const categoryPath = $derived(tree && detail && tree.tree.year === detail.summary.year ? pathOf(tree.tree, detail.summary.category_id).map((c) => c.name).join(' › ') : '');
  const formInfo = $derived(FORMS.find((f) => f.value === body?.form));
  // UNIT-03: the one conversion factor that lets this form be entered in other units.
  const FACTORS = {
    count: { key: 'unit_mass', label: 'Unit mass (g each)', help: 'Lets stock be counted by weighing.' },
    length: { key: 'linear_density', label: 'Linear density (g/m)', help: 'Lets lengths be entered by mass.' },
    area: { key: 'areal_density', label: 'Areal density (g/m²)', help: 'Lets areas be entered by mass.' },
    liquid: { key: 'density', label: 'Density (g/mL)', help: 'Lets it be entered by volume.' },
    filament: { key: 'linear_density', label: 'Grams per meter (g/m)', help: 'Lets it be entered by length (1.75 mm PLA is about 2.98 g/m).' },
  } as const;
  // §30: raw material is priced per kg, by each piece's mass from the density.
  const raw = $derived(part?.kind === 'raw' && !!part.shape);
  const factor = $derived(
    raw
      ? part!.shape === 'sheet'
        ? ({ key: 'areal_density', label: 'Areal density (g/m²)', help: 'Gives each piece’s mass, and its price from the price per kg.' } as const)
        : ({ key: 'density', label: 'Density (g/cm³)', help: 'Gives each piece’s mass, and its price from the price per kg (6061: 2.70).' } as const)
      : body
        ? FACTORS[body.form]
        : null,
  );
  // RAW-04: the kerf, shown and typed in this device's length unit.
  const kerfUnit = lenUnit();
  async function saveKerf(v: string) {
    if (!v.trim()) return save('kerf')(null);
    const mm = parseLen(v, kerfUnit);
    if (!mm) throw new Error('Type a length, like 1/8 or 3 mm.');
    await save('kerf')(mm);
  }
  const factorEditable = $derived((designed ? revEditable : partEditable) && !!factor);
  const unitPrice = (p: string) => {
    const n = Number(p);
    return `$${n >= 1 || n === 0 ? n.toFixed(2) : String(Number(n.toPrecision(3)))}`;
  };

  // Alternates (PART-08): edited as a list, saved when a row loses focus.
  let alternates = $state<{ manufacturer: string; mpn: string }[]>([]);
  $effect(() => {
    alternates = (part?.alternates ?? []).map((a) => ({ ...a }));
  });
  async function saveAlternates() {
    const clean = alternates.filter((a) => a.manufacturer.trim() || a.mpn.trim()).map((a) => ({ manufacturer: a.manufacturer.trim(), mpn: a.mpn.trim() }));
    if (JSON.stringify(clean) === JSON.stringify(part?.alternates ?? [])) return;
    try {
      await save('alternates')(clean);
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
    }
  }

  function describe(e: LedgerEntry): string {
    const p = e.payload as Record<string, unknown>;
    switch (e.type) {
      case 'part.created':
        return `Created as ${p.ipn}`;
      case 'part.field_set':
        return `Changed ${String(p.field).replace('_', ' ')}${p.revision_id ? ` (Rev ${part?.revisions.find((r) => r.id === p.revision_id)?.letter ?? '?'})` : ''}`;
      case 'part.revision_started':
        return `Started Rev ${p.letter} (${p.ipn})`;
      case 'part.revision_locked':
        return `Locked Rev ${part?.revisions.find((r) => r.id === p.revision_id)?.letter ?? '?'}`;
      case 'part.revision_inactive_set':
        return p.inactive ? 'Marked a draft inactive' : 'Made a draft active';
      case 'part.obsolete_set':
        return p.obsolete ? 'Marked obsolete' : 'No longer obsolete';
      case 'part.voided':
        return `Voided: ${p.reason}`;
      case 'part.refiled':
        return `Re-filed from ${p.old_ipn} to ${p.new_ipn}`;
      case 'part.moved':
        return p.from ? `Moved from ${p.from} to ${p.to}` : `Filed in ${p.to}`;
      case 'part.piece_category_set':
        return p.to ? `New pieces filed in ${p.to} by default${p.from ? ` (was ${p.from})` : ''}` : `No default category for new pieces${p.from ? ` (was ${p.from})` : ''}`;
      default:
        return e.type;
    }
  }
  const show = (v: unknown) => (v === null || v === undefined || v === '' ? '—' : typeof v === 'string' ? v : JSON.stringify(v));

  // TRC-04: the part's history as CSV.
  function historyCsv() {
    if (!history || !part) return;
    const rows = [['When', 'Who', 'What', 'Before', 'After']];
    for (const e of history) {
      const p = e.payload as any;
      rows.push([new Date(e.at_ms).toISOString(), who(e.actor_user_id), describe(e), e.type === 'part.field_set' ? show(p.old) : '', e.type === 'part.field_set' ? show(p.new) : '']);
    }
    saveFile(`${part.name}-history.csv`, toCsv(rows), 'text/csv');
  }

  // TRC-07: export as a bundle.
  let bundleOpen = $state(false);
  let bundleTree = $state(true);
  let bundling = $state(false);
  async function exportBundle() {
    if (!part) return;
    bundling = true;
    try {
      const z = await bundleZip(id, ws?.name ?? '', part.id, bundleTree);
      saveFile(z.name, z.data as BlobPart, 'application/zip');
      feedback.toast(`Exported ${z.parts} part${z.parts === 1 ? '' : 's'}${z.missing ? `; ${z.missing} photo${z.missing === 1 ? '' : 's'} couldn’t be read` : ''}.`);
      bundleOpen = false;
    } catch (e) {
      feedback.toast(e instanceof Error ? e.message : String(e), 'error');
    } finally {
      bundling = false;
    }
  }
</script>

{#if noAccess}
  <section class="stack">
    <PageHeader title="No access" />
    <p>You’re not a member of this workspace, or it doesn’t exist.</p>
    <p><a href="/w" onclick={navigate}>Your workspaces</a></p>
  </section>
{:else if ws && tree && detail && part}
  <section class="stack">
    <PageHeader title={part.name}>
      {#snippet crumbs()}
        <nav class="crumbs small" aria-label="Location">
          <a href={`/w/${id}/parts`} onclick={navigate}>Parts</a>{#if categoryPath} <span aria-hidden="true">›</span> <a href={`/w/${id}/parts?category=${detail!.summary.category_id}`} onclick={navigate}>{categoryPath}</a>{/if}
        </nav>
      {/snippet}
      {#snippet status()}
        {#if part!.void}<span class="tag tag-warn">Void</span>{:else if part!.obsolete}<span class="tag tag-muted">Obsolete</span>{/if}
        {#if missingParams.length}<a class="tag tag-warn" href="#sec-params" title="This category requires them">Missing {missingParams.join(', ')}</a>{/if}
        <span class="tag">{part!.is_mix ? 'Recipe' : part!.kind === 'designed' ? 'Designed' : part!.kind === 'raw' ? 'Raw material' : 'Catalog'}</span>
      {/snippet}
      {#snippet meta()}
        <span class="mono" data-testid="ipn">{rev ? rev.ipn : detail!.summary.ipn}</span>{#if detail!.summary.category_code}<span class="mono" data-testid="part-category" title={categoryPath || undefined}>{' · '}{detail!.summary.category_code}</span>{/if}
        {#if formerIpns.length}<span class="small muted" title="Older numbers that still find it: from before part numbers dropped the category, or from the system it was imported from"> · was <span class="mono">{formerIpns.join(', ')}</span></span>{/if}
        {#if detail!.copied_from}<span class="small"> · copied from <a href={`/w/${id}/parts/${detail!.copied_from.id}`} onclick={navigate}>{detail!.copied_from.name}</a></span>{/if}
        {#if part!.imported_from}<span class="small"> · imported from <span class="mono">{part!.imported_from.ipn}</span>{part!.imported_from.workspace_name ? ` in ${part!.imported_from.workspace_name}` : ''}</span>{/if}
        {#if live.presence.filter((p) => p.key !== live.myKey).length}
          <span class="small"> · also here: {[...new Set(live.presence.filter((p) => p.key !== live.myKey).map((p) => p.name))].join(', ')}</span>
        {/if}
      {/snippet}
      {#snippet actions()}
        {#if canEdit}
          <button class="button" class:primary={!editing} aria-pressed={editing} onclick={() => (editing = !editing)}>{editing ? 'Done editing' : 'Edit'}</button>
          {#if designed && draft && rev?.id === draft.id}
            <button class="button" onclick={lock}>Lock Rev {draft.letter}</button>
          {/if}
        {/if}
        <Menu
          items={[
            { label: 'Start a new revision', onselect: () => startRevision(), hidden: !canEdit || !designed || !!draft || !part!.revisions.some((r) => r.locked) },
            { label: 'Copy to a new part', onselect: copy, hidden: !canEdit },
            { label: 'Change category…', onselect: openMove, hidden: !canEdit || part!.kind === 'raw' || !!part!.void },
            { label: 'Mark obsolete', onselect: () => setObsolete(true), hidden: !canEdit || part!.obsolete },
            { label: 'Not obsolete', onselect: () => setObsolete(false), hidden: !canEdit || !part!.obsolete },
            { label: 'History', onselect: () => ((dialogs.history = true), loadHistory()) },
            { label: 'Label…', onselect: () => (labelOpen = true) },
            { label: 'Export as a bundle…', onselect: () => (bundleOpen = true) },
            { label: 'Void…', onselect: openVoid, hidden: !isAdmin || !!part!.void },
            {
              label: 'Void…',
              hidden: isAdmin || !canEdit || !!part!.void,
              onselect: () =>
                confirmAction({
                  title: 'Only admins can void a part',
                  message: 'Ask an admin of this workspace (see More › Members), or mark it obsolete instead: that hides it and can be undone.',
                  confirmLabel: 'OK',
                  cancelLabel: 'Close',
                }),
            },
          ]}
        />
        <!-- After the buttons, and a fixed width (.save-state): its text changes length as it saves,
             which would move them under a finger or a click about to land on Done editing. -->
        {#if canEdit && editing}
          <span class="small muted save-state" role="status">{saveState === 'saving' ? 'Saving…' : saveState === 'failed' ? 'Not saved' : 'Changes save as you go'}{saveState === 'saved' ? ' · saved' : ''}</span>
        {/if}
      {/snippet}
    </PageHeader>

    {#if live.status === 'offline'}<p class="notice small">You’re offline. Inventory needs a connection; changes can’t be saved until you’re back.</p>{/if}
    {#if part.void}
      <p class="notice small">Voided {formatTime(part.void.at_ms)} by {who(part.void.by)}: “{part.void.reason}”. A void part is kept for the record and can’t be changed. Its number is never reused.</p>
    {/if}

    {#if designed}
      <div class="row wrap card rev-bar">
        <!-- The newest revision shows by default; older ones are one pick away, not all on screen. -->
        {#if part.revisions.length > 1}
          <select class="rev-select" aria-label="Revision" value={rev?.letter} onchange={(e) => setParam('rev', (e.currentTarget as HTMLSelectElement).value)}>
            {#each [...part.revisions].reverse() as r, i (r.id)}
              <option value={r.letter}>Rev {r.letter}{!r.locked ? ' · draft' : i === 0 || (i === 1 && !part.revisions.at(-1)?.locked) ? ' · latest' : ' · older'}</option>
            {/each}
          </select>
        {:else if rev}
          <strong>Rev {rev.letter}</strong>
        {/if}
        {#if rev}
          {#if rev.locked}
            <span class="tag tag-locked">Locked{rev.superseded_by ? ` · superseded by Rev ${part.revisions.find((r) => r.id === rev.superseded_by)?.letter}` : ''}</span>
          {:else}
            <span class="tag tag-draft">Draft{rev.inactive ? ' · inactive' : ''}</span>
            {#if canEdit}
              <button class="button small" onclick={() => act(() => api.setDraftInactive(partId, rev.id, !rev.inactive))}>{rev.inactive ? 'Make active' : 'Mark inactive'}</button>
            {/if}
          {/if}
        {/if}
      </div>
      {#if editing && rev?.locked}<p class="small muted">Rev {rev.letter} is locked, so only part-wide fields (name, notes, sourcing, tracking) can change. Start a new revision to change the rest.</p>{/if}
    {/if}

    <div class="card stack part-fields">
      {#if partEditable}
        <LiveField {live} {partId} field="name" label="Name" value={part.name} editable onsave={save('name')} />
      {/if}
      {#if revEditable || (!designed && partEditable)}
        <LiveField {live} {partId} field={`description:${rev?.id ?? ''}`} label="Description" value={body?.description ?? ''} editable multiline maxlength={50000} help="Markdown." onsave={save('description', designed)} />
      {:else if body?.description}
        <Markdown source={body.description} />
      {:else}
        <p class="muted small">No description.</p>
      {/if}

      <dl class="kv">
        {#if raw}
          <!-- RAW-01/02: a shape instead of a unit form; always lot-tracked. -->
          <dt>Shape</dt>
          <dd data-testid="shape"><span class="with-icon"><Icon name={shapeInfo(part.shape!).icon} size={18} /> {shapeInfo(part.shape!).label}</span></dd>
          <dt>Tracking</dt><dd>Lot</dd>
          <dt>Pieces filed under</dt>
          <dd data-testid="piece-category">
            {#if pieceCatLabel}<span class="mono">{pieceCatLabel.code}</span> {pieceCatLabel.path}
            {:else}<span class="muted">Not set</span>{/if}
            {#if canEdit && !part.void}<button type="button" class="button small" onclick={openPieceCat}>Change…</button>{/if}
          </dd>
        {:else}
        <dt>Unit form</dt>
        <dd>
          {#if (designed ? revEditable : partEditable) && !detail.has_stock && body?.form !== requiredForm(part)}
            <select aria-label="Unit form" value={body?.form} onchange={(e) => save('form', designed)((e.currentTarget as HTMLSelectElement).value).catch((err) => feedback.toast(err.message, 'error'))}>
              <!-- PART-02, RAW-15: each kind has one form; one made before keeps its own until changed. -->
              {#each FORMS.filter((f) => f.value === requiredForm(part!) || f.value === body?.form) as f (f.value)}<option value={f.value}>{f.label}</option>{/each}
            </select>
          {:else}
            <span class="with-icon">{#if formInfo}<Icon name={formInfo.icon} size={18} />{/if} {formInfo?.label}</span> <span class="small muted">({formInfo?.unit})</span>
          {/if}
        </dd>
        <dt>Tracking</dt>
        {#if part.kind === 'raw' && part.form === 'filament'}
          <!-- RAW-17: filament is quantity only, or Lot (one per spool, behind the scenes) when it's flight-critical. -->
          <dd data-testid="filament-tracking">
            {#if partEditable && !detail.has_stock}
              <select aria-label="Tracking" value={part.tracking} onchange={(e) => save('tracking')((e.currentTarget as HTMLSelectElement).value).catch((err) => feedback.toast(err.message, 'error'))}>
                {#each TRACKING.filter((t) => t.value !== 'serial') as t (t.value)}<option value={t.value}>{t.label}</option>{/each}
              </select>
            {:else}
              {TRACKING.find((t) => t.value === part!.tracking)?.label}
            {/if}
          </dd>
        {:else if part.kind === 'raw'}
          <!-- RAW-15: a material, liquid or not, is always lot-tracked (a liquid's lot per container is handled when stock is added). -->
          <dd>Lot</dd>
          <dt>Stock filed under</dt>
          <dd data-testid="piece-category">
            {#if pieceCatLabel}<span class="mono">{pieceCatLabel.code}</span> {pieceCatLabel.path}
            {:else}<span class="muted">Not set</span>{/if}
            {#if canEdit && !part.void}<button type="button" class="button small" onclick={openPieceCat}>Change…</button>{/if}
          </dd>
        {:else}
        <dd>
          {#if partEditable && !detail.has_stock && !part.is_mix}
            <select aria-label="Tracking" value={part.tracking} onchange={(e) => save('tracking')((e.currentTarget as HTMLSelectElement).value).catch((err) => feedback.toast(err.message, 'error'))}>
              {#each TRACKING as t (t.value)}<option value={t.value}>{t.label}</option>{/each}
            </select>
          {:else}
            {TRACKING.find((t) => t.value === part!.tracking)?.label}
          {/if}
        </dd>
        {/if}
        {/if}
        <dt>Source</dt>
        <dd>
          {#if partEditable}
            <select aria-label="Source" value={part.source ?? ''} onchange={(e) => save('source')((e.currentTarget as HTMLSelectElement).value || null).catch((err) => feedback.toast(err.message, 'error'))}>
              <option value="">Not set</option>
              <option value="make">Make</option>
              <option value="buy">Buy</option>
            </select>
          {:else}
            {part.source === 'make' ? 'Make' : part.source === 'buy' ? 'Buy' : '—'}
          {/if}
        </dd>
      </dl>

      {#if partEditable}
        <div class="field-grid">
          {#if part.kind === 'catalogue'}
            <LiveField {live} {partId} field="manufacturer" label="Manufacturer" value={part.manufacturer} editable onsave={save('manufacturer')} />
            <LiveField {live} {partId} field="mpn" label="Manufacturer part number" value={part.mpn} editable onsave={save('mpn')} />
          {/if}
          {#if raw}
            <LiveField {live} {partId} field="est_price" label="Price per kg (USD)" value={part.est_price ?? ''} editable inputmode="decimal" placeholder="0.00" help="With the density, prices what each cut uses." onsave={(v) => save('est_price')(optional(v))} />
            <LiveField {live} {partId} field="kerf" label={`Kerf (${kerfUnit})`} value={part.kerf ? lenIn(part.kerf, kerfUnit) : ''} editable inputmode="decimal" placeholder={lenIn(DEFAULT_KERF_MM, kerfUnit)} help="What each cut takes. Blank: ⅛ in (3.175 mm). Type mm or in after the number to use the other unit." onsave={saveKerf} />
          {:else}
          <LiveField {live} {partId} field="est_price" label={`Estimated price (USD per ${formInfo?.unit ?? 'ea'})`} value={part.est_price ?? ''} editable inputmode="decimal" placeholder={detail.summary.price_source === 'supplier' && detail.summary.price ? detail.summary.price : '0.00'} help="Blank uses the preferred supplier’s price." onsave={(v) => save('est_price')(optional(v))} />
          {/if}
          <LiveField {live} {partId} field="min_qty" label={raw ? 'Minimum stock (pieces)' : 'Minimum stock'} value={part.min_qty ?? ''} editable inputmode="decimal" onsave={(v) => save('min_qty')(optional(v))} />
          <LiveField {live} {partId} field="lead_days" label="Lead time (days)" value={part.lead_days ?? ''} editable inputmode="decimal" onsave={(v) => save('lead_days')(optional(v))} />
          {#if part.source !== 'buy' && part.kind !== 'raw'}
            <LiveField {live} {partId} field="build_hours" label="Build time (hours)" value={part.build_hours ?? ''} editable inputmode="decimal" onsave={(v) => save('build_hours')(optional(v))} />
          {/if}
          {#if factor && factorEditable}
            <LiveField {live} {partId} field={`factors:${rev?.id ?? ''}`} label={factor.label} value={body?.factors?.[factor.key] ?? ''} editable inputmode="decimal" help={factor.help} onsave={(v) => save('factors', designed)({ ...body?.factors, [factor.key]: optional(v) })} />
          {/if}
          {#if part.form === 'filament'}
            <!-- RAW-17: what one spool holds, for entering and showing it in spools. -->
            <LiveField {live} {partId} field="factors:spool" label="Grams per spool" value={part.factors?.spool_mass ?? ''} editable inputmode="decimal" placeholder="1000" help="Blank: 1 kg." onsave={(v) => save('factors')({ ...part!.factors, spool_mass: optional(v) })} />
          {/if}
          {#if hasContainers(part)}
            <!-- RAW-18: filled in on each new container. -->
            <LiveField {live} {partId} field="tare" label={`Empty ${part.form === 'liquid' ? 'container' : 'spool'} weight (g)`} value={part.tare ?? ''} editable inputmode="decimal" placeholder="Not set" help="Filled in on each one added; lets it be counted by weighing it whole." onsave={(v) => save('tare')(optional(v))} />
          {/if}
          {#if designed && revEditable}
            <LiveField {live} {partId} field={`design_mass:${rev?.id}`} label="Design mass (g)" value={rev?.design_mass ?? ''} editable inputmode="decimal" onsave={(v) => save('design_mass', true)(optional(v))} />
          {/if}
        </div>
        {#if part.kind === 'catalogue'}
          <div class="stack-tight">
            <span class="small">Alternates (other manufacturers’ equivalents)</span>
            {#each alternates as a, i (i)}
              <div class="row param-row">
                <input aria-label="Alternate manufacturer" placeholder="Manufacturer" bind:value={a.manufacturer} maxlength="200" onblur={saveAlternates} />
                <input aria-label="Alternate part number" placeholder="Part number" bind:value={a.mpn} maxlength="200" onblur={saveAlternates} />
                <button class="button icon" aria-label="Remove alternate" onclick={() => ((alternates = alternates.filter((_, j) => j !== i)), saveAlternates())}>×</button>
              </div>
            {/each}
            <div><button class="button small" onclick={() => alternates.push({ manufacturer: '', mpn: '' })}>Add alternate</button></div>
          </div>
        {/if}
      {:else}
        <dl class="kv">
          {#if part.kind === 'catalogue'}
            <dt>Manufacturer</dt><dd>{show(part.manufacturer)}{part.mpn ? ` · ${part.mpn}` : ''}</dd>
            {#if part.alternates.length}<dt>Alternates</dt><dd>{part.alternates.map((a) => `${a.manufacturer} ${a.mpn}`.trim()).join(' · ')}</dd>{/if}
          {/if}
          {#if raw}
            <dt>Price per kg</dt><dd>{part.est_price ? `${unitPrice(part.est_price)}/kg` : '—'}</dd>
            <dt>Kerf</dt><dd data-testid="kerf">{fmtLen(part.kerf ?? DEFAULT_KERF_MM)}{part.kerf ? '' : ' (default)'}</dd>
          {:else}
          <dt>Estimated price</dt>
          <dd>
            {#if detail.summary.price}{unitPrice(detail.summary.price)} per {formInfo?.unit}{#if detail.summary.price_source === 'supplier'}{' '}<span class="small muted">(preferred supplier)</span>{/if}{:else}—{/if}
          </dd>
          {/if}
          {#if factor}<dt>{factor.label}</dt><dd>{body?.factors?.[factor.key] ?? '—'}</dd>{/if}
          {#if part.form === 'filament'}<dt>Grams per spool</dt><dd data-testid="spool-g">{part.factors?.spool_mass ?? '1000 (default)'}</dd>{/if}
          {#if hasContainers(part)}<dt>Empty {part.form === 'liquid' ? 'container' : 'spool'} weight</dt><dd data-testid="part-tare">{part.tare ? `${part.tare} g` : '—'}</dd>{/if}
          <dt>Minimum stock</dt><dd>{show(part.min_qty)}</dd>
          <dt>Lead time</dt><dd>{part.lead_days ? `${part.lead_days} days` : '—'}</dd>
          {#if part.source !== 'buy' && part.kind !== 'raw'}<dt>Build time</dt><dd>{part.build_hours ? `${part.build_hours} h` : '—'}</dd>{/if}
          {#if designed}<dt>Design mass</dt><dd>{rev?.design_mass ? `${rev.design_mass} g` : '—'}</dd>{/if}
        </dl>
      {/if}
    </div>

    <!-- PART-06: no parameters and not editing them: nothing to show (Edit at the top adds some). -->
    {#if (designed ? revEditable : partEditable) || body?.parameters.length || missingParams.length}
    <div class="row wrap">
      <h2 class="grow" id="sec-params">Parameters</h2>
      {#if canEdit && !editing && !part.void}<button class="button small" aria-label="Edit parameters" onclick={() => editSection('sec-params', designed)}>Edit</button>{/if}
    </div>
    {#if (designed ? revEditable : partEditable)}
      <div class="card stack-tight" data-section="sec-params" oninput={() => (paramsTouched = true)}>
        {#each params as p, i (i)}
          <div class="row param-row">
            <input aria-label="Parameter name" placeholder="Name" bind:value={p.name} maxlength="100" onblur={saveParams} />
            <input aria-label="Value" placeholder="Value" bind:value={p.value} maxlength="1000" onblur={saveParams} />
            <input aria-label="Unit" placeholder="Unit" class="param-unit" bind:value={p.unit} maxlength="20" onblur={saveParams} />
            <button class="button icon" aria-label="Remove parameter" onclick={() => ((paramsTouched = true), (params = params.filter((_, j) => j !== i)), saveParams())}>×</button>
          </div>
        {/each}
        <button class="button" onclick={() => ((paramsTouched = true), params.push({ name: '', value: '', unit: null }))}>Add parameter</button>
      </div>
    {:else if body?.parameters.length || missingParams.length}
      <dl class="kv card">
        {#each body?.parameters ?? [] as p (p.name)}<dt>{p.name}</dt><dd>{p.value}{p.unit ? ` ${p.unit}` : ''}</dd>{/each}
        {#each missingParams as name (name)}<dt>{name}</dt><dd class="warn-text" data-testid="missing-param">Missing: this category requires it</dd>{/each}
      </dl>
    {/if}
    {#if (designed ? revEditable : partEditable) && missingParams.length}
      <p class="small warn-text" role="status">This category requires {missingParams.join(', ')}.</p>
    {/if}
    {/if}

    <PartStock {live} workspaceId={id} {part} unit={formInfo?.unit ?? 'ea'} canEdit={canEdit} {members} />

    {#if designed ? rev : part}
      <PartPhotos
        workspaceId={id}
        name={part.name}
        photos={(designed ? rev?.photos : part.photos) ?? []}
        editable={designed ? revEditable : partEditable}
        onsave={(list) => save('photos', designed)(list)}
      />
    {/if}

    {#if designed && rev && tree}
      <BomSection {live} workspaceId={id} {part} {rev} {tree} editable={revEditable} onedit={canEdit && !editing && !part.void ? () => editSection('bom-heading', true) : undefined} onchange={(p, summary) => detail && (detail = { ...detail, part: p, summary })} />
    {/if}


    <LabelDialog
      bind:open={labelOpen}
      workspaceId={id}
      title={`Label: ${part.name}`}
      records={[{ kind: 'part', id: part.id, ipn: rev ? rev.ipn : detail.summary.ipn, name: part.name, category: detail.summary.category_code }]}
    />
    <LabelDialog bind:open={moveLabelOpen} workspaceId={id} title={`New labels: ${part.name}`} records={moveLabels} />

    {#if makesOlder.length}
      <div class="banner banner-warn stack-tight" role="status">
        <span>Rev {justLocked?.letter} is locked. {makesOlder.length === 1 ? 'This procedure still makes' : 'These procedures still make'} an earlier revision. Start a new revision of {makesOlder.length === 1 ? 'it' : 'them'} to make Rev {justLocked?.letter}:</span>
        <ul>{#each makesOlder as p (p.revision_id)}<li><a href={`/p/${p.procedure_id}`} onclick={navigate}>{p.title}</a> <span class="small muted">Rev {p.letter}</span></li>{/each}</ul>
        <button class="button small" onclick={() => (justLocked = null)}>Dismiss</button>
      </div>
    {/if}

    {#if designed && !part.void}
      <!-- Made by (link-a-procedure-to-what-it-builds.md): the procedures that build it, or a way to start one. -->
      <h2>Made by</h2>
      {#if makers.length}
        <ul class="list card">
          {#each makers as p (p.revision_id)}
            <li><a href={`/p/${p.procedure_id}/rev/${p.letter}`} onclick={navigate}>{p.title}</a> <span class="small muted">Rev {p.letter}</span></li>
          {/each}
        </ul>
      {:else}
        <div class="card stack-tight">
          <p class="muted">No procedure builds this yet. A build procedure’s runs use the BOM and put what they make into stock.</p>
          {#if canCreateProcedure}<div class="row"><button class="button" onclick={newBuildProcedure}>New build procedure</button></div>{/if}
        </div>
      {/if}
      <NewProcedureDialog bind:open={buildDialog} workspaceId={id} initialTitle={`Build ${part.name}`} destination={(pid) => `/p/${pid}/rev/A?makes=${partId}`} />
    {/if}

    {#if users.length}
      <h2>Used by procedures</h2>
      <ul class="list card">
        {#each users as p (p.revision_id + p.role)}
          <li><a href={`/p/${p.procedure_id}/rev/${p.letter}`} onclick={navigate}>{p.title}</a> <span class="small muted">Rev {p.letter} {ROLE[p.role]}</span></li>
        {/each}
      </ul>
    {/if}

    {#if usedIn.length}
      <h2>Used in</h2>
      {#if splitShare !== null && splitShare !== 100}
        <p class="small notice" role="status" data-testid="split-total">The parts split out of it take {splitShare}% of its cost and mass between them: their shares should add up to 100%.</p>
      {/if}
      <ul class="list card used-in">
        {#each usedIn as u (u.part.id)}
          <li>
            <a href={`/w/${id}/parts/${u.part.id}`} onclick={navigate}><span class="mono small">{u.part.ipn}</span> {u.part.name}</a>
            {#if u.split}
              <!-- BOM-11: split out of this part, with its share of the cost and mass. -->
              <span class="small muted" data-testid="used-split">Rev {u.revisions.at(-1)} · split out of it: {u.split.per} from each, {u.split.share}% of its cost</span>
            {:else if u.blanks?.length}
              <!-- RAW-09: what it cuts from this material, in blanks. -->
              <span class="small muted" data-testid="used-blanks">Rev {u.revisions.at(-1)} · uses {u.per} {u.per === '1' ? 'blank' : 'blanks'}: {u.blanks.map(blankText).join('; ')}</span>
            {:else}
            <span class="small muted">Rev {u.revisions.at(-1)}{#if u.per}{' · '}uses {u.per}{(formInfo?.unit ?? 'ea') !== 'ea' ? ` ${formInfo?.unit}` : ''}{u.is_mix ? ` per ${u.unit}` : ''}{/if}</span>
            {/if}
            {#if u.enough_for !== null}
              <!-- BOM-06: what this part's stock alone would make of it. -->
              <span class="small enough-for" data-testid="enough-for">Enough for <strong>{u.enough_for}{u.is_mix && u.unit !== 'ea' ? ` ${u.unit}` : ''}</strong></span>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}

    <div class="row wrap">
      <h2 class="grow" id="sec-notes">Notes</h2>
      {#if canEdit && !editing && !part.void}<button class="button small" aria-label="Edit notes" onclick={() => editSection('sec-notes', false)}>Edit</button>{/if}
    </div>
    {#if partEditable}
      <div data-section="sec-notes"><LiveField {live} {partId} field="notes" label="Notes" value={part.notes} editable multiline maxlength={10000} help="Plain text. Notes stay editable after a revision is locked." onsave={save('notes')} /></div>
    {:else if part.notes}
      <p class="card plain-text">{part.notes}</p>
    {:else}
      <p class="muted small">None.</p>
    {/if}

    {#if !designed || part.suppliers.length || partEditable}
      <div class="row wrap">
        <h2 class="grow">Suppliers</h2>
        {#if partEditable}<button class="button" onclick={() => (dialogs.suppliers = true)}>Edit suppliers</button>{/if}
      </div>
      {#if part.suppliers.length}
        <ul class="list card supplier-list">
          {#each part.suppliers as s (s.id)}
            <li class="row wrap">
              <strong>{s.supplier}</strong>
              {#if s.preferred}<span class="tag tag-ok">Preferred</span>{/if}
              <span class="mono small">{s.sku}</span>
              <span class="small">{s.pack_amount} {s.pack_unit} per pack</span>
              {#if s.revision_id}<span class="small">for Rev {part.revisions.find((r) => r.id === s.revision_id)?.letter}</span>{/if}
              {#if s.price_breaks[0]}<span class="small">from {money(s.price_breaks[0].usd)}</span>{/if}
              {#if s.url}<a class="small" href={s.url} target="_blank" rel="noopener noreferrer">Open</a>{/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p class="muted small">None yet.</p>
      {/if}
    {/if}
  </section>

  {#if tree && detail}
    <CopyPartDialog
      bind:open={copying}
      workspaceId={id}
      {tree}
      source={{ id: part.id, name: part.name, kind: part.kind, isMix: part.is_mix, categoryId: tree.tree.year === detail.summary.year ? detail.summary.category_id : null }}
    />
  {/if}
  <SuppliersDialog bind:open={dialogs.suppliers} {part} form={body?.form ?? 'count'} onsave={(list) => save('suppliers')(list)} />

  <Dialog bind:open={dialogs.history} title="History">
    {#if history === null}
      <p class="muted">Loading…</p>
    {:else}
      <div class="row"><button class="button small" onclick={historyCsv}>Export CSV</button></div>
      <ol class="list history">
        {#each history as e (e.id)}
          <li>
            <div><strong>{describe(e)}</strong></div>
            {#if e.type === 'part.field_set'}<div class="small mono">{show((e.payload as any).old)} → {show((e.payload as any).new)}</div>{/if}
            <div class="small muted">{who(e.actor_user_id)} · {formatTime(e.at_ms)}</div>
          </li>
        {/each}
      </ol>
    {/if}
  </Dialog>

  <Dialog bind:open={bundleOpen} title="Export as a bundle">
    <div class="stack">
      <p>A bundle is a zip of this part’s details and photos that another workspace can import. It gets new numbers there and keeps a note that it came from here. Stock and history stay here.</p>
      {#if (rev?.bom.length ?? 0) > 0}
        <label class="chip-toggle"><input type="checkbox" bind:checked={bundleTree} /> Include every part in its BOM, all the way down</label>
      {/if}
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (bundleOpen = false)}>Cancel</button>
        <button type="button" class="button primary" disabled={bundling} onclick={exportBundle}>Download bundle</button>
      </div>
    </div>
  </Dialog>

  <Dialog bind:open={dialogs.void} title="Void this part?">
    <form class="stack" onsubmit={doVoid}>
      <p>Voiding is final. The part stays on record but can’t be changed or used, and its number is never reused. Use <em>Mark obsolete</em> instead if it might come back.</p>
      {#if usedIn.length}
        <div class="notice stack-tight">
          <strong>{usedIn.length} part{usedIn.length === 1 ? ' uses' : 's use'} it in a BOM</strong>
          <ul class="small">
            {#each usedIn as u (u.part.id)}<li><span class="mono">{u.part.ipn}</span> {u.part.name} (Rev {u.revisions.join(', ')})</li>{/each}
          </ul>
          <span class="small">Their BOMs will flag it as void.</span>
        </div>
      {/if}
      {#if procs.length}
        <div class="notice stack-tight">
          <strong>{procs.length} procedure revision{procs.length === 1 ? ' uses' : 's use'} it</strong>
          <ul class="small">
            {#each procs as p (p.revision_id + p.role)}<li>{p.title} (Rev {p.letter}, {ROLE[p.role]})</li>{/each}
          </ul>
        </div>
      {/if}
      {#if voidStock.length}
        <div class="notice stack-tight">
          <strong>{voidStock.length} stock item{voidStock.length === 1 ? ' is' : 's are'} still on hand</strong>
          <ul class="small">
            {#each voidStock.slice(0, 8) as v (v.item.id)}<li>{v.item.qty}{v.unit ? ` ${v.unit}` : ''} in {v.location?.join(' › ') ?? 'no location'}{v.item.serial ? ` (SN ${v.item.serial})` : ''}</li>{/each}
            {#if voidStock.length > 8}<li>and {voidStock.length - 8} more</li>{/if}
          </ul>
          <span class="small">They stay on record but can’t be used in builds.</span>
        </div>
      {/if}
      <label>Type <strong class="mono">{detail.summary.ipn}</strong> to confirm <input bind:value={voidIpn} autocomplete="off" /></label>
      <label>Reason <input bind:value={voidReason} maxlength="500" required /></label>
      {#if voidError}<p class="error" role="alert">{voidError}</p>{/if}
      <div class="row dialog-actions">
        <button type="button" class="button" onclick={() => (dialogs.void = false)}>Cancel</button>
        <button class="button danger-solid" disabled={voidIpn.trim().toUpperCase() !== detail.summary.ipn.toUpperCase() || !voidReason.trim()}>Void part</button>
      </div>
    </form>
  </Dialog>

  <Dialog bind:open={dialogs.pieceCat} title={part?.shape ? 'Pieces filed under' : 'Stock filed under'}>
    {#if tree}
      <form class="stack" onsubmit={(e) => (e.preventDefault(), pieceCat && savePieceCat(pieceCat))}>
        <p>When stock of {part.name} is added, its pieces are filed here unless someone picks another. Pieces already in stock stay where they are.</p>
        <CategoryPicker tree={tree.tree} bind:value={pieceCat} label="Filed under" anyLevel />
        <div class="row dialog-actions">
          <button type="button" class="button" onclick={() => (dialogs.pieceCat = false)}>Cancel</button>
          {#if part.piece_category}<button type="button" class="button" onclick={() => savePieceCat('')}>No default</button>{/if}
          <button class="button primary" disabled={!pieceCat}>Save</button>
        </div>
      </form>
    {/if}
  </Dialog>

  <Dialog bind:open={dialogs.move} title="Change category">
    {#if move.done}
      <div class="stack" data-testid="moved">
        <p>{partCode(detail.summary)} is now in {categoryPath || detail.summary.category_code}.</p>
        <p class="small muted">
          Labels already printed{move.from ? ` say ${move.from}` : ''}. Print new ones for the part{move.items.length ? ` and its ${move.items.length} stock item${move.items.length === 1 ? '' : 's'}` : ''} when you can; the old ones still scan.
        </p>
        <div class="row dialog-actions">
          <button type="button" class="button" onclick={() => (dialogs.move = false)}>Done</button>
          <button type="button" class="button primary" onclick={() => ((dialogs.move = false), (moveLabelOpen = true))}>Print new labels</button>
        </div>
      </div>
    {:else}
      <form class="stack" onsubmit={doMove}>
        <p>{detail.summary.ipn} keeps its number{move.from ? `; ${move.from} beside it changes` : ''}. The move is kept in its history.</p>
        <CategoryPicker tree={tree.tree} bind:value={move.to} />
        <div class="row dialog-actions">
          <button type="button" class="button" onclick={() => (dialogs.move = false)}>Cancel</button>
          <button class="button primary" disabled={!move.to}>Move</button>
        </div>
      </form>
    {/if}
  </Dialog>
{:else}
  <LoadState {error} onretry={load} />
{/if}
