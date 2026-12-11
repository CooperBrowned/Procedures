<script lang="ts">
  import Menu, { type MenuItem } from '../components/Menu.svelte';
  import { navigate, router } from '../router.svelte';
  import type { WorkspaceSummary } from '../api';
  import { tabOfPath } from '../workspace/current.svelte';

  // docs/ui-flows/navigation.md §3: Home · Procedures · Parts · Stock · More. A row under the top
  // bar on desktop; a bar at the bottom of a phone's screen, where a thumb reaches (UI-02).
  let { ws }: { ws: WorkspaceSummary } = $props();

  const base = $derived(`/w/${encodeURIComponent(ws.id)}`);
  const tab = $derived(tabOfPath(router.path));
  const isAdmin = $derived(ws.role === 'admin');

  // Everyone sees all three; non-admins get them read-only (§3).
  const more = $derived<MenuItem[]>([
    { label: 'Categories & part numbers', current: router.path === `${base}/categories`, onselect: () => router.go(`${base}/categories`) },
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
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 11 12 4l8 7v8a1 1 0 0 1-1 1h-4v-6H9v6H5a1 1 0 0 1-1-1z" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" /></svg>
      <span>Home</span>
    </a>
    <a href={`${base}/procedures`} aria-current={tab === 'procedures' ? 'page' : undefined} onclick={navigate}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 5h10M9 12h10M9 19h10" stroke="currentColor" stroke-width="2" stroke-linecap="round" /><path d="m3.5 5 1.2 1.2L7 4M3.5 12l1.2 1.2L7 11M3.5 19l1.2 1.2L7 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
      <span>Procedures</span>
    </a>
    <a href={`${base}/parts`} aria-current={tab === 'parts' ? 'page' : undefined} onclick={navigate}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="3" fill="none" stroke="currentColor" stroke-width="2" /><path d="M12 3v3M12 18v3M3 12h3M18 12h3M5.6 5.6l2.1 2.1M16.3 16.3l2.1 2.1M5.6 18.4l2.1-2.1M16.3 7.7l2.1-2.1" stroke="currentColor" stroke-width="2" stroke-linecap="round" /></svg>
      <span>Parts</span>
    </a>
    <a href={`${base}/stock`} aria-current={tab === 'stock' ? 'page' : undefined} onclick={navigate}>
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 8 12 4l9 4-9 4zM3 8v8l9 4 9-4V8M12 12v8" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" /></svg>
      <span>Stock</span>
    </a>
    <Menu items={more} label="More workspace pages" triggerClass={`ws-tab-more${tab === 'more' ? ' is-current' : ''}`}>
      {#snippet trigger()}
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="5" cy="12" r="1.8" fill="currentColor" /><circle cx="12" cy="12" r="1.8" fill="currentColor" /><circle cx="19" cy="12" r="1.8" fill="currentColor" /></svg>
        <span>More</span>
      {/snippet}
    </Menu>
  </div>
</nav>
