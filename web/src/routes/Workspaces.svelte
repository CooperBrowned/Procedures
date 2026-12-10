<script lang="ts">
  import { ROLE_LABEL, workspaces, type WorkspaceSummary } from '../lib/api';
  import Icon from '../lib/components/Icon.svelte';
  import LoadState from '../lib/components/LoadState.svelte';
  import NameDialog from '../lib/components/NameDialog.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { flag, setFlag } from '../lib/urlstate';

  // WS-01..03: the workspaces I'm in. Archived ones are hidden unless asked for (WS-09).
  let list = $state<WorkspaceSummary[] | null>(null);
  let error = $state('');
  let creating = $state(false);
  const showArchived = $derived(flag('archived'));
  const shown = $derived((list ?? []).filter((w) => showArchived || !w.archived));

  async function load() {
    try {
      list = await workspaces.list();
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  load();

  const href = (w: WorkspaceSummary) => (w.personal ? '/' : `/w/${w.id}`);
</script>

<section class="stack">
  <PageHeader title="Workspaces">
    {#snippet actions()}
      <button class="button primary" onclick={() => (creating = true)}>New workspace</button>
    {/snippet}
  </PageHeader>

  <p class="muted">
    A workspace is a shared space for a team: everyone in it can see its procedures and runs (and, soon, its parts and stock) with the role
    they were given. Your personal workspace is just for you.
  </p>

  <div class="row wrap">
    <h2 class="grow">Your workspaces</h2>
    <label class="chip-toggle"><input type="checkbox" checked={showArchived} onchange={(e) => setFlag('archived', (e.currentTarget as HTMLInputElement).checked)} /> Show archived</label>
  </div>

  {#if list}
    <ul class="items card">
      {#each shown as w (w.id)}
        <li>
          <a class="item" href={href(w)} onclick={navigate}>
            <span class="item-icon is-folder"><Icon name="workspace" /></span>
            <span class="item-text">
              <span class="item-title-line">
                <span class="item-name">{w.personal ? 'Personal' : w.name}</span>
                {#if w.archived}<span class="tag">Archived</span>{/if}
              </span>
              <span class="item-meta">{w.personal ? 'Only you' : `${w.members} member${w.members === 1 ? '' : 's'}`} · {ROLE_LABEL[w.role]}</span>
            </span>
            <span class="chevron"><Icon name="chevron" size={18} /></span>
          </a>
        </li>
      {/each}
    </ul>
  {:else}
    <LoadState {error} onretry={load} />
  {/if}
</section>

<NameDialog
  bind:open={creating}
  title="New workspace"
  label="Name"
  submitLabel="Create"
  maxlength={100}
  onsubmit={async (name) => {
    const { id } = await workspaces.create(name);
    router.go(`/w/${id}`);
  }}
/>
