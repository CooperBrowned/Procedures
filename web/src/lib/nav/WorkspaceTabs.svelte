<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import Menu, { type MenuItem } from '../components/Menu.svelte';
  import { navigate, router } from '../router.svelte';
  import type { WorkspaceSummary } from '../api';
  import { tabOfPath } from '../workspace/current.svelte';

  // docs/ui-flows/navigation.md §3: Home · Procedures · Runs · Schedule · Parts · Stock · More: each
  // kind of thing next to its instances (a procedure and its runs, a part and its stock). A row under
  // the top bar on desktop; a bar at the bottom of a phone's screen, where a thumb reaches (UI-02).
  // A phone's bar has room for six, so there Schedule is the first item under More (SCHED-01).
  let { ws }: { ws: WorkspaceSummary } = $props();

  const base = $derived(`/w/${encodeURIComponent(ws.id)}`);
  const tab = $derived(tabOfPath(router.path));
  const isAdmin = $derived(ws.role === 'admin');
  const phoneQuery = typeof matchMedia === 'function' ? matchMedia('(max-width: 767px)') : null;
  let phone = $state(phoneQuery?.matches ?? false);
  $effect(() => {
    const on = () => (phone = !!phoneQuery?.matches);
    phoneQuery?.addEventListener('change', on);
    return () => phoneQuery?.removeEventListener('change', on);
  });

  // Everyone sees all three; non-admins get them read-only (§3).
  const more = $derived<MenuItem[]>([
    { label: 'Schedule', hidden: !phone, current: tab === 'schedule', onselect: () => router.go(`${base}/schedule`) },
    { label: 'Categories & part numbers', divider: phone, current: router.path === `${base}/categories`, onselect: () => router.go(`${base}/categories`) },
    {
      label: ws.personal ? 'Members' : isAdmin ? 'Members & invite links' : 'Members',
      current: router.path === `${base}/members`,
      onselect: () => router.go(`${base}/members`),
    },
    { label: 'Workspace settings', current: router.path === `${base}/settings`, onselect: () => router.go(`${base}/settings`) },
  ]);
</script>

<nav class="ws-tabs" aria-label="Workspace">
  <div class="ws-tabs-inner">
    <a href={base} aria-current={tab === 'home' ? 'page' : undefined} onclick={navigate}>
      <Icon name="home" size={24} />
      <span>Home</span>
    </a>
    <a href={`${base}/procedures`} aria-current={tab === 'procedures' ? 'page' : undefined} onclick={navigate}>
      <Icon name="procedures" size={24} />
      <span>Procedures</span>
    </a>
    <a href={`${base}/runs`} aria-current={tab === 'runs' ? 'page' : undefined} onclick={navigate}>
      <Icon name="runs" size={24} />
      <span>Runs</span>
    </a>
    <a class="ws-tab-wide" href={`${base}/schedule`} aria-current={tab === 'schedule' ? 'page' : undefined} onclick={navigate}>
      <Icon name="schedule" size={24} />
      <span>Schedule</span>
    </a>
    <a href={`${base}/parts`} aria-current={tab === 'parts' ? 'page' : undefined} onclick={navigate}>
      <Icon name="parts" size={24} />
      <span>Parts</span>
    </a>
    <a href={`${base}/stock`} aria-current={tab === 'stock' ? 'page' : undefined} onclick={navigate}>
      <Icon name="stock" size={24} />
      <span>Stock</span>
    </a>
    <Menu items={more} label="More workspace pages" triggerClass={`ws-tab-more${tab === 'more' || (phone && tab === 'schedule') ? ' is-current' : ''}`}>
      {#snippet trigger()}
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="5" cy="12" r="1.8" fill="currentColor" /><circle cx="12" cy="12" r="1.8" fill="currentColor" /><circle cx="19" cy="12" r="1.8" fill="currentColor" /></svg>
        <span>More</span>
      {/snippet}
    </Menu>
  </div>
</nav>
