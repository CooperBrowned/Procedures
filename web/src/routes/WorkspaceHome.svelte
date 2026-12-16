<script lang="ts">
  import NewProcedureDialog from '../lib/components/NewProcedureDialog.svelte';
  import { isNoAccess, workspaces, type RecentEdits, type WorkspaceDetail } from '../lib/api';
  import Icon from '../lib/components/Icon.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import RunList from '../lib/components/RunList.svelte';
  import { inventory, itemName, type LowStockRow } from '../lib/inventory/api';
  import { recentItems } from '../lib/offline/cache';
  import { savedFirst } from '../lib/offline/fresh';
  import { navigate, router } from '../lib/router.svelte';
  import { runsApi, type RunSummary } from '../lib/run/api';
  import ScanDialog from '../lib/scan/ScanDialog.svelte';
  import { current } from '../lib/workspace/current.svelte';
  import { ago, formatTime } from '../lib/time';
  import { runTitle } from '../lib/run/title';
  import { procedureNumber, runNumber } from '../lib/numbers';
  import { session } from '../lib/session.svelte';

  // docs/ui-flows/navigation.md §4: what someone opening the app wants first.
  let { id }: { id: string } = $props();

  let ws = $state<WorkspaceDetail | null>(null);
  let error = $state('');
  let noAccess = $state(false);
  let scanning = $state(false);
  let newProcedure = $state(false);

  // 1. Continue where you left off: open runs I worked on, from the server; offline, the ones this
  // device worked on.
  let recentRuns = $state<RunSummary[]>([]);
  let serverRuns = $state<RunSummary[] | null>(null);
  let viewedProcs = $state<{ id: string; title: string; usedAt: number; workspace_id: string | null }[]>([]);
  // UI-09: what I edited, opened or worked on last here, from any device (procedures, runs, parts,
  // stock), so it reads the same on a phone and a computer. Offline, the procedures this device
  // opened stand in.
  type Recent = { key: string; kind: 'procedure' | 'run' | 'part' | 'item'; href: string; name: string; code?: string; meta: string; verb: string; ms: number };
  let edited = $state<RecentEdits | null>(null);
  let invRecent = $state<Awaited<ReturnType<ReturnType<typeof inventory>['recent']>>>([]);
  let moreRecent = $state(false);
  const KIND = { procedure: 'Procedure', run: 'Run', part: 'Part', item: 'Stock' } as const;
  // The tab bar's icons, so a part looks like Parts and a stock item like Stock.
  const ICON = { procedure: 'procedures', run: 'run', part: 'parts', item: 'stock' } as const;
  const recent = $derived.by(() => {
    const rows: Recent[] = [];
    // PROC-04, RUN-03b: procedures and runs show their numbers, as parts and stock do.
    const pcode = (p: { code?: string | null; letter?: string | null }) => procedureNumber(p.code, p.letter) ?? undefined;
    for (const p of edited?.procedures ?? []) rows.push({ key: `procedure:${p.id}`, kind: 'procedure', href: `/p/${p.id}`, name: p.title, code: pcode(p), meta: '', verb: 'Edited', ms: p.ms });
    const opened = edited?.opened
      ? edited.opened.map((p) => ({ id: p.id, title: p.title, code: pcode(p), ms: p.ms }))
      : viewedProcs.filter((v) => v.workspace_id === id).map((p) => ({ id: p.id, title: p.title, code: undefined, ms: p.usedAt }));
    for (const p of opened) rows.push({ key: `procedure:${p.id}`, kind: 'procedure', href: `/p/${p.id}`, name: p.title, code: p.code, meta: '', verb: 'Opened', ms: p.ms });
    for (const r of edited?.runs ?? [])
      rows.push({ key: `run:${r.id}`, kind: 'run', href: `/r/${r.id}`, name: runTitle(r, r.name), code: runNumber(r) ?? undefined, meta: r.state === 'completed' ? 'Completed' : '', verb: 'Worked on', ms: r.ms });
    for (const x of invRecent) {
      if (x.kind === 'part') rows.push({ key: `part:${x.part.id}`, kind: 'part', href: `/w/${id}/parts/${x.part.id}`, name: x.part.name, code: x.part.ipn, meta: '', verb: 'Edited', ms: x.ms });
      else {
        const where = x.view.location?.at(-1);
        rows.push({ key: `item:${x.view.item.id}`, kind: 'item', href: `/w/${id}/stock/${x.view.item.id}`, name: itemName(x.view), code: x.view.ipn, meta: where ?? '', verb: 'Edited', ms: x.ms });
      }
    }
    rows.sort((a, b) => b.ms - a.ms);
    // Runs already listed above aren't repeated.
    const seen = new Set<string>([...continueRuns, ...assigned].map((r) => `run:${r.id}`));
    return rows.filter((r) => !seen.has(r.key) && !!seen.add(r.key));
  });
  const RECENT_SHOWN = 6;
  // Drafts being written in this workspace (editors), so getting back to one is one tap.
  let drafts = $state<Awaited<ReturnType<typeof workspaces.drafts>>>([]);
  // 2. Assigned to me: from every workspace, so assignments don't hide behind the switcher.
  let assigned = $state<RunSummary[]>([]);
  // 3. Needs attention.
  let low = $state<LowStockRow[]>([]);
  // Get started (a new workspace): what exists yet.
  let partCount = $state<number | null>(null);
  let hasCategories = $state<boolean | null>(null);

  const canEdit = $derived(!!ws && !ws.archived && (ws.role === 'editor' || ws.role === 'admin'));
  const isAdmin = $derived(ws?.role === 'admin');
  const continueRuns = $derived((serverRuns ?? recentRuns).filter((r) => !assigned.some((a) => a.id === r.id)));
  // The workspace's overdue runs and runs with issues (check-on-the-teams-runs.md §1).
  let overdueCount = $state(0);
  let issueCount = $state(0);
  function showRuns(e: MouseEvent, filters: { overdue?: boolean; issues?: boolean }) {
    e.preventDefault();
    // Keeps the order picked on the Runs page (UI-08).
    let sort: string | null = null;
    try {
      sort = (JSON.parse(localStorage.getItem('procedures.runFilters') ?? '{}') as { sort?: string | null }).sort ?? null;
    } catch {
      /* none saved */
    }
    localStorage.setItem('procedures.runFilters', JSON.stringify({ state: 'open', assignee: '', overdue: !!filters.overdue, issues: !!filters.issues, sort }));
    router.go(`/w/${id}/runs`);
  }
  const title = $derived(ws ? (ws.personal ? 'Personal' : ws.name) : '');

  // NFR-07: everything is asked for at once, so it goes out as one request rather than a chain.
  // Drafts need my role here: when the switcher's list already says I can edit, they go too.
  const drafter = (role: string | null | undefined) => role === 'editor' || role === 'admin';
  async function load() {
    const draftsAsked = drafter(current.list?.find((w) => w.id === id)?.role) ? workspaces.drafts(id) : null;
    const asked = workspaces.get(id);
    runsApi
      .inWorkspace(id, { overdue: true })
      .then((r) => (overdueCount = r.runs.length))
      .catch(() => {});
    runsApi
      .inWorkspace(id, { issues: true })
      .then((r) => (issueCount = r.runs.length))
      .catch(() => {});
    // Continue and Recent come from the server, so a phone and a computer agree (navigation.md §4):
    // the open runs I worked on, in the order I last did.
    Promise.all([workspaces.recent(id), runsApi.inWorkspace(id, { state: 'open', sort: 'mine' })])
      .then(([r, open]) => {
        edited = r;
        const mine = new Set(r.runs.map((x) => x.id));
        serverRuns = open.runs.filter((x) => mine.has(x.id) && !x.inactive).slice(0, 5);
      })
      .catch(() => {});
    const inv = inventory(id);
    inv
      .recent()
      .then((r) => (invRecent = r))
      .catch(() => {});
    inv
      .lowStock()
      .then((r) => (low = r.low))
      .catch(() => {});
    inv
      .tree()
      .then((t) => {
        hasCategories = t.tree.categories.length > 0;
        partCount = Object.values(t.used).reduce((a, b) => a + b, 0);
      })
      .catch(() => {});
    runsApi
      .assigned()
      .then((r) => (assigned = r))
      .catch(() => {});
    recentItems<RunSummary>(8)
      .then((r) => {
        recentRuns = r.runs.filter((x) => x.state === 'open' && !x.inactive).slice(0, 5);
        viewedProcs = r.procedures;
      })
      .catch(() => {});
    try {
      ws = await asked;
      error = '';
    } catch (e) {
      draftsAsked?.catch(() => {});
      if (isNoAccess(e)) noAccess = true;
      else error = e instanceof Error ? e.message : String(e);
      return;
    }
    if (drafter(ws.role))
      (draftsAsked ?? workspaces.drafts(id))
        .then((d) => {
          if (drafter(ws?.role)) drafts = d;
        })
        .catch(() => {});
    else draftsAsked?.catch(() => {});
  }
  savedFirst(load);

  // Get started: each line goes once it's done, and the whole list can be hidden for good.
  const hideKey = () => `procedures.getStarted.hidden:${id}`;
  let hidden = $state(localStorage.getItem(hideKey()) === '1');
  const steps = $derived(
    ws
      ? [
          { key: 'procedure', show: canEdit && ws.procedures.length === 0, label: 'Write your first procedure', action: () => (newProcedure = true) },
          { key: 'categories', show: isAdmin && hasCategories === false, label: 'Set up part categories and part numbers', href: `/w/${id}/categories` },
          { key: 'parts', show: canEdit && hasCategories === true && partCount === 0, label: 'Bring in your parts list (CSV)', href: `/w/${id}/parts?import=1` },
          { key: 'invite', show: isAdmin && !ws.personal && (current.ws?.members ?? 2) < 2, label: 'Invite your team', href: `/w/${id}/members` },
        ].filter((s) => s.show)
      : [],
  );
  function hideSteps() {
    hidden = true;
    localStorage.setItem(hideKey(), '1');
  }
</script>

{#if noAccess}
  <section class="stack">
    <PageHeader title="No access" />
    <p>You’re not a member of this workspace, or it doesn’t exist. Ask one of its admins to add you or send you an invite link.</p>
    <p><a href="/w" onclick={navigate}>Your workspaces</a></p>
  </section>
{:else if ws}
  <section class="stack">
    <PageHeader {title}>
      {#snippet status()}
        {#if ws!.archived}<span class="tag">Archived</span>{/if}
      {/snippet}
    </PageHeader>

    {#if ws.archived}
      <p class="notice small">This workspace is archived, so everything in it is read-only.</p>
    {/if}

    <!-- §4: in the shop, a label is usually the fastest way in. -->
    <button class="button primary scan-hero" onclick={() => (scanning = true)}>
      <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true"><path d="M4 8V5a1 1 0 0 1 1-1h3M16 4h3a1 1 0 0 1 1 1v3M20 16v3a1 1 0 0 1-1 1h-3M8 20H5a1 1 0 0 1-1-1v-3M4 12h16" fill="none" stroke="currentColor" stroke-width="1.25" stroke-linecap="round" /></svg>
      Scan a label
    </button>

    {#if steps.length && !hidden}
      <div class="card get-started">
        <div class="row">
          <h2 class="grow">Get started</h2>
          <button class="button small" onclick={hideSteps} aria-label="Hide Get started">Hide</button>
        </div>
        <ul class="plain-list">
          {#each steps as s (s.key)}
            <li>
              {#if s.href}<a href={s.href} onclick={navigate}>{s.label}</a>{:else}<button class="link-button" onclick={s.action}>{s.label}</button>{/if}
            </li>
          {/each}
        </ul>
      </div>
    {/if}

    {#if continueRuns.length}
      <h2>Continue where you left off</h2>
      <RunList runs={continueRuns} showProcedure />
    {/if}

    {#if assigned.length}
      <h2>Assigned to me</h2>
      <RunList runs={assigned} showProcedure />
    {/if}

    {#if low.length || overdueCount || issueCount}
      <h2>Needs attention</h2>
      <ul class="card plain-list attention">
        {#if low.length}
          <li><a href={`/w/${id}/low-stock`} onclick={navigate}>{low.length <= 2 ? `${low.map((r) => r.part.name).join(' and ')} ${low.length === 1 ? 'is' : 'are'} low on stock` : `${low.length} parts are low on stock`}</a></li>
        {/if}
        {#if overdueCount}
          <li><a href={`/w/${id}/runs`} onclick={(e) => showRuns(e, { overdue: true })}>{overdueCount} open run{overdueCount === 1 ? ' is' : 's are'} past {overdueCount === 1 ? 'its' : 'their'} deadline</a></li>
        {/if}
        {#if issueCount}
          <li><a href={`/w/${id}/runs`} onclick={(e) => showRuns(e, { issues: true })}>{issueCount} open run{issueCount === 1 ? ' has' : 's have'} issues</a></li>
        {/if}
      </ul>
    {/if}

    {#if drafts.length}
      <h2>Drafts in progress</h2>
      <ul class="items card">
        {#each drafts as d (d.procedure_id)}
          <li>
            <a class="item" href={`/p/${d.procedure_id}/rev/${d.letter}`} onclick={navigate}>
              <span class="item-text">
                <span class="item-title-line"><span class="item-name">{d.title}</span> <span class="tag tag-draft">Rev {d.letter}</span></span>
                <span class="item-meta">Started {formatTime(d.created_ms)} by {d.created_by === session.me?.id ? 'you' : d.creator_name}</span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
    {/if}

    {#if recent.length}
      <h2>Recent</h2>
      <ul class="items card recent">
        {#each moreRecent ? recent : recent.slice(0, RECENT_SHOWN) as r (r.key)}
          <li>
            <a class="item" href={r.href} onclick={navigate}>
              <span class="item-icon recent-{r.kind}" aria-hidden="true"><Icon name={ICON[r.kind]} size={18} /></span>
              <span class="item-text">
                <span class="item-name">{r.name}</span>
                <span class="item-meta">{KIND[r.kind]}{#if r.code}{' · '}<span class="mono">{r.code}</span>{/if}{#if r.meta}{' · '}{r.meta}{/if} · {r.verb} {ago(r.ms)}</span>
              </span>
            </a>
          </li>
        {/each}
      </ul>
      {#if recent.length > RECENT_SHOWN}
        <button class="link-button recent-more" onclick={() => (moreRecent = !moreRecent)}>{moreRecent ? 'Show fewer' : `Show ${recent.length - RECENT_SHOWN} more`}</button>
      {/if}
    {/if}

    {#if !continueRuns.length && !assigned.length && !recent.length && !drafts.length && !(steps.length && !hidden)}
      <p class="muted">
        Nothing waiting for you here. Your procedures are under <a href={`/w/${id}/procedures`} onclick={navigate}>Procedures</a>, parts under
        <a href={`/w/${id}/parts`} onclick={navigate}>Parts</a> and stock under <a href={`/w/${id}/stock`} onclick={navigate}>Stock</a>.
      </p>
    {/if}
  </section>

  <ScanDialog bind:open={scanning} />
  <NewProcedureDialog bind:open={newProcedure} workspaceId={id} />
{:else}
  <LoadState {error} onretry={load} />
{/if}
