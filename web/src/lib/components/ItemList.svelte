<script lang="ts">
  import type { ListItem } from '../api';
  import { navigate } from '../router.svelte';
  import Icon from './Icon.svelte';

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
          <span class="item-icon" class:is-folder={item.kind === 'folder'}><Icon name={item.kind === 'folder' ? 'folder' : 'procedures'} /></span>
          <span class="item-text">
            <span class="item-title-line">
              <span class="item-name">{item.name}</span>
              {#if item.inactive}<span class="tag">Inactive</span>{/if}
            </span>
            <span class="item-meta"
              >{#if item.workspace_name !== undefined}{item.workspace_personal ? 'Personal' : (item.workspace_name ?? 'Shared with me')}{item.folder_name ? ` › ${item.folder_name}` : ''}{:else}{item.kind === 'folder' ? 'Folder' : 'Procedure'}{/if} · {item.owner_name}</span
            >
          </span>
          <span class="chevron"><Icon name="chevron" size={18} /></span>
        </a>
      </li>
    {/each}
  </ul>
{/if}
