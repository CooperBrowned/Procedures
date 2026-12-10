<script lang="ts">
  import { workspaces, type Person } from '../api';

  // RUN-04 (amended v0.3): pick members of the procedure's workspace. Used when starting a run and
  // when assigning one, so both work the same way: chosen people as chips, search as you type.
  let {
    chosen,
    onadd,
    onremove,
    workspaceId,
    label = 'Find people in this workspace',
  }: {
    chosen: { id: string; display_name: string }[];
    onadd: (u: Person) => void;
    onremove: (id: string) => void;
    workspaceId: string;
    label?: string;
  } = $props();

  let query = $state('');
  let people = $state<Person[]>([]);
  let error = $state('');
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function search() {
    try {
      people = await workspaces.people(workspaceId, query.trim());
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  function onInput() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(search, 250);
  }

  search();
  const results = $derived(people.filter((p) => !chosen.some((c) => c.id === p.id)).slice(0, 20));
</script>

<div class="stack-tight">
  {#if chosen.length}
    <ul class="chips">
      {#each chosen as a (a.id)}
        <li class="chip">
          <span>{a.display_name}</span>
          <button type="button" class="chip-remove" aria-label={`Unassign ${a.display_name}`} onclick={() => onremove(a.id)}>×</button>
        </li>
      {/each}
    </ul>
  {/if}
  <label>
    <span class="sr-only">{label}</span>
    <input type="search" bind:value={query} oninput={onInput} placeholder="Search by name or email" onkeydown={(e) => e.key === 'Enter' && e.preventDefault()} />
  </label>
  {#if error}<p class="field-error small">{error}</p>{/if}
  <ul class="list">
    {#each results as p (p.id)}
      <li>
        <button type="button" class="button wide person-add" onclick={() => onadd(p)}>+ {p.display_name} <span class="muted small">&nbsp;{p.email}</span></button>
      </li>
    {:else}
      <li class="muted small">{query.trim() ? 'Nobody matches.' : 'Nobody in this workspace matches yet.'}</li>
    {/each}
  </ul>
</div>
