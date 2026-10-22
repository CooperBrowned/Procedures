<script lang="ts">
  import { logout, updateMe } from '../lib/api';
  import { connection } from '../lib/connection.svelte';
  import { cacheStats, clearCache } from '../lib/offline/cache';
  import { deviceStorage } from '../lib/offline/device.svelte';
  import { session } from '../lib/session.svelte';
  import { loadThemePreference, saveThemePreference, type ThemePreference } from '../lib/theme';
  import { confirmAction, feedback } from '../lib/ui/feedback.svelte';

  const themes: { value: ThemePreference; label: string }[] = [
    { value: 'system', label: 'Match system' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];

  let name = $state(session.me?.display_name ?? '');
  let saving = $state(false);
  let message = $state('');
  let theme = $state<ThemePreference>(loadThemePreference());
  let stats = $state<{ items: number; bytes: number | null; quota: number | null } | null>(null);

  const loadStats = async () => (stats = await cacheStats().catch(() => null));
  loadStats();

  function size(bytes: number): string {
    const units = ['B', 'KB', 'MB', 'GB'];
    let n = bytes;
    let i = 0;
    while (n >= 1024 && i < units.length - 1) (n /= 1024), i++;
    return `${n.toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
  }

  // OFF-02d: clear what isn't kept forever or waiting to sync.
  async function clear() {
    const ok = await confirmAction({
      title: 'Clear offline copies?',
      message: 'Items you keep offline forever, and anything waiting to sync, stay on this device. Everything else downloads again when you open it.',
      confirmLabel: 'Clear',
    });
    if (!ok) return;
    const n = await clearCache();
    feedback.toast(`Cleared ${n} item${n === 1 ? '' : 's'}.`);
    await loadStats();
  }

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

  <section class="card stack" aria-labelledby="offline-h">
    <h2 id="offline-h">Offline on this device</h2>
    {#if stats}
      <p>
        {stats.items} saved item{stats.items === 1 ? '' : 's'}{#if stats.bytes !== null}{`, using ${size(stats.bytes)}`}{#if stats.quota}{` of ${size(stats.quota)} available`}{/if}{/if}.
      </p>
    {/if}
    <p class="muted small">
      Procedures and runs you open are saved automatically for 30 days. Use <strong>Keep offline</strong> in a procedure’s or run’s menu to keep it longer.
    </p>
    {#if deviceStorage.persisted === false}
      <p class="banner small" role="note">This browser may clear offline copies if the device runs low on space. Installing the app usually prevents this.</p>
    {/if}
    <div class="row">
      <button class="button" onclick={clear}>Clear offline copies</button>
    </div>
  </section>

  <div class="card">
    <button class="button danger" onclick={signOut}>Sign out</button>
  </div>
</section>
