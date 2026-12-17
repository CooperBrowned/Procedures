<script lang="ts">
  import { untrack } from 'svelte';
  import { inventory, type Split, type UsedIn } from './api';

  // BOM-11: this part is split out of a BOM line's part, with others (flaps cut out of a tube):
  // how many one gives, and their share of its cost and mass. The other parts split out of it
  // are listed so the shares can be made to add up to 100%.
  let {
    workspaceId,
    partId,
    child,
    split,
    onsave,
  }: {
    workspaceId: string;
    /** The part whose BOM this is. */
    partId: string;
    child: { id: string; name: string };
    split: Split | null | undefined;
    onsave: (split: Split | null) => void;
  } = $props();

  let on = $state(untrack(() => !!split));
  let per = $state(untrack(() => split?.per ?? '1'));
  let share = $state(untrack(() => split?.share ?? ''));
  let error = $state('');
  let others = $state<UsedIn[]>([]);

  $effect(() => {
    const id = child.id;
    inventory(workspaceId)
      .whereUsed(id)
      .then((u) => {
        others = u.filter((x) => x.split && x.part.id !== partId);
        // What's left of 100% once the others have their share.
        if (!share) share = String(Math.max(0, 100 - sumOf(others)));
      })
      .catch(() => {
        if (!share) share = '100';
      });
  });

  const sumOf = (u: UsedIn[]) => u.reduce((n, x) => n + Number(x.split?.share ?? 0), 0);
  const total = $derived(sumOf(others) + (Number(share) || 0));

  function toggle(next: boolean) {
    on = next;
    error = '';
    if (!next && split) onsave(null);
  }

  function save() {
    const p = per.trim();
    const s = share.trim();
    if (!/^\d+$/.test(p) || Number(p) < 1 || Number(p) > 1000) return void (error = `One ${child.name} gives a whole number of this part, 1 to 1000.`);
    if (!/^\d*\.?\d+$/.test(s) || Number(s) <= 0 || Number(s) > 100) return void (error = 'The share is a percent, more than 0 and at most 100.');
    error = '';
    onsave({ per: p, share: s });
  }
</script>

<fieldset class="stack-tight split-form">
  <legend class="small">Split</legend>
  <label class="check-inline split-check">
    <input type="checkbox" checked={on} onchange={(e) => toggle((e.currentTarget as HTMLInputElement).checked)} />
    <span>This part is cut out of {child.name} along with other parts, like flaps cut out of a tube</span>
  </label>
  {#if on}
    <div class="row wrap">
      <label class="small split-field">One {child.name} gives <input class="short" inputmode="numeric" aria-label={`How many of this part one ${child.name} gives`} bind:value={per} /> of this part</label>
      <label class="small split-field">Their share of its cost and mass <input class="short" inputmode="decimal" aria-label={`Share of ${child.name}'s cost and mass`} bind:value={share} /> %</label>
    </div>
    {#if others.length}
      <p class="small muted" data-testid="split-others">
        Also split out of it: {others.map((o) => `${o.part.name} ${o.split?.per === '1' ? '' : `(${o.split?.per}) `}${o.split?.share}%`).join(', ')}.
        With this part, {total}%{total === 100 ? '.' : ': the shares should add up to 100%.'}
      </p>
    {/if}
    <div class="row">
      <button type="button" class="button small primary" onclick={save}>{split ? 'Save split' : 'Split it'}</button>
    </div>
    {#if error}<p class="field-error" role="alert">{error}</p>{/if}
  {/if}
</fieldset>
