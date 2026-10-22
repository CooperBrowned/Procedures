<script lang="ts">
  import { logout, updateMe } from '../lib/api';
  import { connection } from '../lib/connection.svelte';
  import { session } from '../lib/session.svelte';
  import { loadThemePreference, saveThemePreference, type ThemePreference } from '../lib/theme';
  import { confirmAction } from '../lib/ui/feedback.svelte';

  const themes: { value: ThemePreference; label: string }[] = [
    { value: 'system', label: 'Match system' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];

  let name = $state(session.me?.display_name ?? '');
  let saving = $state(false);
  let message = $state('');
  let theme = $state<ThemePreference>(loadThemePreference());

  async function saveName(e: SubmitEvent) {
    e.preventDefault();
    saving = true;
    message = '';
    try {
      session.me = await updateMe(name);
      message = 'Saved.';
    } catch (err) {
      message = err instanceof Error ? err.message : 'Could not save.';
    } finally {
      saving = false;
    }
  }

  async function signOut() {
    // AUTH-08: warn before signing out with unsynced changes.
    if (connection.unsynced > 0) {
      const n = connection.unsynced;
      const ok = await confirmAction({
        title: 'Sign out with unsynced changes?',
        warning: `${n} unsynced change${n === 1 ? '' : 's'}`,
        message: 'These changes are only on this device. If you sign out now they may be lost.',
        confirmLabel: 'Sign out anyway',
        danger: true,
      });
      if (!ok) return;
    }
    await logout();
    session.me = null;
  }
</script>

<section class="stack">
  <h1>Settings</h1>

  <form class="card stack" onsubmit={saveName}>
    <h2>Profile</h2>
    <label>
      Display name
      <input bind:value={name} maxlength="100" required autocomplete="name" />
    </label>
    <p class="muted">Email: {session.me?.email} (from your Google account)</p>
    <div class="row">
      <button class="button primary" disabled={saving}>Save</button>
      {#if message}<span role="status">{message}</span>{/if}
    </div>
  </form>

  <fieldset class="card stack">
    <legend>Appearance</legend>
    {#each themes as t (t.value)}
      <label class="row">
        <input type="radio" name="theme" value={t.value} bind:group={theme} onchange={() => saveThemePreference(theme)} />
        {t.label}
      </label>
    {/each}
  </fieldset>

  <div class="card">
    <button class="button danger" onclick={signOut}>Sign out</button>
  </div>
</section>
