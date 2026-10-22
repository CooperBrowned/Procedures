<script lang="ts">
  import type { ListItem } from '../api';
  import { navigate } from '../router.svelte';

  let { folders = [], procedures = [], empty = 'Nothing here yet.' }: { folders?: ListItem[]; procedures?: ListItem[]; empty?: string } = $props();

  const href = (i: ListItem) => (i.kind === 'folder' ? `/f/${i.id}` : `/p/${i.id}`);
</script>

{#if folders.length === 0 && procedures.length === 0}
  <p class="card empty muted">{empty}</p>
{:else}
  <ul class="items card">
    {#each [...folders, ...procedures] as item (item.kind + item.id)}
      <li>
        <a class="item" href={href(item)} onclick={navigate}>
          <span class="item-icon" aria-hidden="true">{item.kind === 'folder' ? '📁' : '📄'}</span>
          <span class="grow">
            <span class="item-name">{item.name}</span>
            {#if item.inactive}<span class="tag">Inactive</span>{/if}
            <span class="muted small item-meta">
              {item.kind === 'folder' ? 'Folder' : 'Procedure'} · {item.owner_name}
            </span>
          </span>
        </a>
      </li>
    {/each}
  </ul>
{/if}
