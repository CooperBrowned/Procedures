<script lang="ts">
  import { router } from '../router.svelte';

  // UI-07: search procedures by title.
  let { initial = '' }: { initial?: string } = $props();
  let q = $state('');

  $effect(() => {
    q = initial;
  });

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const term = q.trim();
    if (term) router.go(`/search?q=${encodeURIComponent(term)}`);
  }
</script>

<form class="row" role="search" onsubmit={submit}>
  <label class="grow">
    <span class="sr-only">Search procedures</span>
    <input type="search" bind:value={q} placeholder="Search procedures by title" />
  </label>
  <button class="button">Search</button>
</form>
