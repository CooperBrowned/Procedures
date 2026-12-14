<script lang="ts">
  import type { ListItem } from '../api';
  import { procedureNumber } from '../numbers';
  import { navigate } from '../router.svelte';
  import Icon from './Icon.svelte';

  // A list of procedures. Each says where it lives: its workspace (search, Shared with me) or the
  // category it's filed under (PROC-03, `category` names it), else just "Procedure".
  let {
    procedures = [],
    empty = 'Nothing here yet.',
    category,
  }: { procedures?: ListItem[]; empty?: string; category?: (categoryId: string | null) => string } = $props();

  function where(item: ListItem): string {
    if (item.workspace_name !== undefined) return item.workspace_personal ? 'Personal' : (item.workspace_name ?? 'Shared with me');
    return category?.(item.category_id) || 'Procedure';
  }
</script>

{#if procedures.length === 0}
  <p class="card empty muted">{empty}</p>
{:else}
  <ul class="items card" aria-label="Procedures">
    {#each procedures as item (item.id)}
      <li>
        <a class="item" href={`/p/${item.id}`} onclick={navigate}>
          <span class="item-icon"><Icon name="procedures" /></span>
          <span class="item-text">
            <span class="item-title-line">
              <span class="item-name">{item.name}</span>
              {#if item.inactive}<span class="tag">Inactive</span>{/if}
            </span>
            <span class="item-meta">{#if item.code}<span class="mono" data-testid="procedure-number">{procedureNumber(item.code, item.letter)}</span>{" · "}{/if}{where(item)} · {item.owner_name}</span>
          </span>
          <span class="chevron"><Icon name="chevron" size={18} /></span>
        </a>
      </li>
    {/each}
  </ul>
{/if}
