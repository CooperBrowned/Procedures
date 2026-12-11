<script lang="ts">
  import { ROLE_HELP, ROLE_LABEL, workspaces, type InvitePreview } from '../lib/api';
  import LoadState from '../lib/components/LoadState.svelte';
  import PageHeader from '../lib/components/PageHeader.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { current } from '../lib/workspace/current.svelte';

  // WS-06: open an invite link → see what it does → join at once (no approval step).
  let { token }: { token: string } = $props();

  let preview = $state<InvitePreview | null>(null);
  let error = $state('');
  let busy = $state(false);

  async function load() {
    try {
      preview = await workspaces.previewInvite(token);
      error = '';
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  load();

  async function join() {
    busy = true;
    error = '';
    try {
      const res = await workspaces.acceptInvite(token);
      // §5: land in the workspace you just joined, and come back to it next time.
      await current.load(true);
      current.visit(res.workspace_id);
      router.go(`/w/${res.workspace_id}`, { replace: true });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  // A link never lowers anyone's role, so joining does nothing for someone at or above it.
  const rank = { viewer: 0, editor: 1, admin: 2 } as const;
  const already = $derived(!!preview?.current_role && rank[preview.current_role] >= rank[preview.role]);
</script>

<section class="stack narrow">
  <PageHeader title="Join a workspace" />
  {#if preview}
    <div class="card stack">
      <p>You’ve been invited to <strong>{preview.workspace_name}</strong> as {preview.role === 'editor' ? 'an' : 'a'} <strong>{ROLE_LABEL[preview.role].toLowerCase()}</strong>.</p>
      <p class="muted small">{ROLE_HELP[preview.role]}</p>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if preview.problem}
        <p class="error" role="alert">You can’t join with this link: {preview.problem}. Ask an admin of the workspace for a new one.</p>
      {:else if already}
        <p>You’re already {preview.current_role === 'admin' ? 'an' : 'a'} {ROLE_LABEL[preview.current_role!].toLowerCase()} there.</p>
        <div class="row"><a class="button primary" href={`/w/${preview.workspace_id}`} onclick={navigate}>Open {preview.workspace_name}</a></div>
      {:else}
        <div class="row">
          <a class="button" href="/" onclick={navigate}>Not now</a>
          <button class="button primary" disabled={busy} onclick={join}>Join {preview.workspace_name}</button>
        </div>
      {/if}
    </div>
  {:else}
    <LoadState {error} onretry={load} />
  {/if}
</section>
