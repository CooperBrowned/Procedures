<script lang="ts">
  import { untrack } from 'svelte';
  import { router } from '../router.svelte';

  // UI-07: search procedures by title. On the search page results follow your typing.
  let { initial = '', live = false, autofocus = false }: { initial?: string; live?: boolean; autofocus?: boolean } = $props();
  let q = $state('');
  let input: HTMLInputElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | null = null;

  // Follow the URL, but don't fight the typing (e.g. strip a space just typed).
  $effect(() => {
    const next = initial;
    if (untrack(() => q.trim()) !== next) q = next;
  });

  $effect(() => {
    if (autofocus) input?.focus();
  });

  function show(term: string, replace: boolean) {
    const params = new URLSearchParams(location.search);
    params.set('q', term);
    router.go(`/search?${params}`, { replace });
  }

  function onInput() {
    if (!live) return;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => q.trim() && show(q.trim(), true), 300);
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const term = q.trim();
    if (term) show(term, live);
  }
</script>

<form class="row" role="search" onsubmit={submit}>
  <label class="grow">
    <span class="sr-only">Search</span>
    <input type="search" bind:this={input} bind:value={q} oninput={onInput} placeholder="Search procedures, runs, parts and stock" />
  </label>
  <button class="button">Search</button>
</form>
